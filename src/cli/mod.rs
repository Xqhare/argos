use eshu::Cli;

use crate::error::ArgosResult;

// mod clean;
mod common_flags;
// mod config;
// mod deps;
// mod logs;
mod run;
// mod status;

pub fn setup_cli<'cli>() -> ArgosResult<Cli<'cli>> {
    todo!()
}

mod move_this_into_athena_or_smth {
    use std::fmt::Display;

    use nemesis::NemesisError;
    use thoth::Thoth;

    // TODO: Naming (better than the StringLayoutAndFormatHelper it started out as but still
    // ehh)
    pub struct TextLayout<'txt> {
        thoth: &'txt Thoth,
        elements: Vec<TextElement>,
        spaces_per_tab: u8,
        separator: char,
        max_width: u8,
        current_col: usize,
    }
    impl<'txt> TextLayout<'_> {
        /// Create a new Text Formatter.
        ///
        /// Requires an externally managed `Thoth` instance.
        pub fn new(max_width: u8, thoth: &'txt Thoth) -> Result<TextLayout<'txt>, NemesisError> {
            Self::new_custom_managed(thoth, 4, 32, '-', max_width)
        }
        /// Custom creation.
        ///
        /// # Arguments
        ///
        /// - thoth: Any externally managed `Thoth` instance
        /// - spaces_per_tab: self documenting
        /// - element_count: The amount of space the inner `elements` vector pre-allocates
        /// - seperator_char: The char used to print the seperator element
        /// - max_width: The maximum amount of displayable characters per line
        pub fn new_custom_managed(
            thoth: &'txt Thoth,
            spaces_per_tab: u8,
            element_count: usize,
            separator_char: char,
            max_width: u8,
        ) -> Result<TextLayout<'txt>, NemesisError> {
            Ok(TextLayout {
                thoth,
                elements: Vec::with_capacity(element_count),
                spaces_per_tab,
                separator: separator_char,
                max_width,
                current_col: 0,
            })
        }
        pub fn add_newline(&mut self) {
            self.elements.push(TextElement::from("\n"));
            self.current_col = 0;
        }
        pub fn add_paragraph(&mut self) {
            self.add_newline();
            self.add_newline();
        }
        pub fn add_repeating_full_width(&mut self, char: char) {
            let sep = char
                .encode_utf8(&mut [0u8; 4])
                .repeat(self.max_width as usize);
            self.elements.push(TextElement::from(sep));
            self.current_col += usize::from(self.max_width);
        }
        pub fn add_separator(&mut self) {
            let sep = self.separator;
            self.add_repeating_full_width(sep);
        }
        pub fn add_element<E: Into<TextElement>>(
            &mut self,
            element: E,
        ) -> Result<(), NemesisError> {
            let txt_element = element.into();
            for (idx, line) in txt_element.text.split('\n').enumerate() {
                let tmp = self.elements.last().cloned();
                if idx > 0 {
                    self.add_newline();
                }
                // let tabs = if let Some(previous) = tmp
                //     && !previous.text.ends_with('\n')
                //     && previous.text != "\n"
                // {
                //     0
                // } else {
                //     txt_element.tabs
                // };
                self.add_single_line(line, txt_element.tabs)?;
            }
            Ok(())
        }

        fn add_single_line(&mut self, text: &str, tabs: u8) -> Result<(), NemesisError> {
            let max_width = usize::from(self.max_width);
            let indent_len = usize::from(tabs) * usize::from(self.spaces_per_tab);

            // Fast path: pure ASCII has 1 byte == 1 grapheme
            if text.is_ascii() && self.current_col + indent_len + text.len() <= max_width {
                self.elements.push(TextElement {
                    text: text.to_string(),
                    tabs,
                });
                self.current_col += indent_len + text.len();
                return Ok(());
            }

            let graphemes = self.thoth.segment(text)?;
            if self.current_col + indent_len + graphemes.len() <= max_width {
                self.elements.push(TextElement {
                    text: text.to_string(),
                    tabs,
                });
                self.current_col += indent_len + graphemes.len();
                return Ok(());
            }

            let mut cursor = 0;
            while cursor < graphemes.len() {
                let remaining = graphemes.len() - cursor;
                let used = self.current_col + indent_len;

                // If the current line has no room left, wrap to a fresh line first
                if used >= max_width && self.current_col > 0 {
                    self.add_newline();
                    continue;
                }

                // Always allow at least 1 grapheme on a fresh line so we cannot infinite-loop
                // when indent_len >= max_width
                let avail = max_width.saturating_sub(used).max(1);

                if remaining <= avail {
                    let chunk: String = graphemes[cursor..].concat();
                    self.elements.push(TextElement { text: chunk, tabs });
                    self.current_col += indent_len + remaining;
                    break;
                }

                // Search up to and including `cursor + avail` so a whitespace right at the
                // boundary lets all `avail` preceding graphemes stay on this line
                let break_offset = graphemes[cursor..=cursor + avail]
                    .iter()
                    .rposition(|g| is_whitespace(g.as_str()));

                match break_offset {
                    Some(ws) if ws > 0 => {
                        let chunk: String = graphemes[cursor..cursor + ws].concat();
                        self.elements.push(TextElement { text: chunk, tabs });
                        self.add_newline();
                        cursor += ws + 1;
                    }
                    Some(0) if self.current_col > 0 => {
                        // Leading space right before a word that won't fit on the rest of this line
                        self.add_newline();
                        cursor += 1;
                    }
                    None if self.current_col > 0 => {
                        // Word doesn't fit on the remainder of this line; retry on a fresh line
                        self.add_newline();
                    }
                    _ => {
                        // Single word wider than a full line; hard-break at `avail`
                        let chunk: String = graphemes[cursor..cursor + avail].concat();
                        self.elements.push(TextElement { text: chunk, tabs });
                        self.add_newline();
                        cursor += avail;
                    }
                }
            }

            Ok(())
        }
    }
    impl Display for TextLayout<'_> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let tab = " ".repeat(self.spaces_per_tab as usize);
            for element in self.elements.iter() {
                write!(f, "{}", tab.repeat(element.tabs as usize))?;
                write!(f, "{}", element.text)?;
            }
            Ok(())
        }
    }
    fn is_whitespace(str: &str) -> bool {
        str.chars().any(|c| c.is_whitespace())
    }
    #[derive(Debug, Clone)]
    pub struct TextElement {
        text: String,
        tabs: u8,
    }
    impl From<&str> for TextElement {
        fn from(value: &str) -> Self {
            TextElement {
                text: value.to_string(),
                tabs: 0,
            }
        }
    }
    impl From<String> for TextElement {
        fn from(value: String) -> Self {
            TextElement {
                text: value,
                tabs: 0,
            }
        }
    }
    impl TextElement {
        pub fn with_indent_level(mut self, tab_amount: u8) -> Self {
            self.tabs = tab_amount;
            self
        }
    }

    #[test]
    fn general_txt_layout() {
        let thoth = Thoth::new().unwrap();
        let txt_fmt = TextLayout::new(24, &thoth);
        assert!(txt_fmt.is_ok());
        let mut txt_fmt = txt_fmt.unwrap();
        txt_fmt.add_element("First line!").unwrap();
        txt_fmt.add_newline();
        txt_fmt.add_element("Second line!").unwrap();
        txt_fmt.add_element("Still second line!").unwrap();
        assert_eq!(
            txt_fmt.to_string(),
            "First line!\nSecond line!Still second\nline!".to_string()
        );
        txt_fmt.add_newline();
        txt_fmt.add_element("Short text.").unwrap();
        txt_fmt.add_element(" Followed by a longer text that in itself is much longer than the defined maximum width for the TextFormatter struct.").unwrap();
        assert_eq!(txt_fmt.to_string(),
            "First line!\nSecond line!Still second\nline!\nShort text. Followed by\na longer text that in\nitself is much longer\nthan the defined maximum\nwidth for the\nTextFormatter struct.".to_string()
            );
    }
    #[test]
    fn indented_txt_layout() {
        let thoth = Thoth::new().unwrap();
        let txt_fmt = TextLayout::new(24, &thoth);
        assert!(txt_fmt.is_ok());
        let mut txt_fmt = txt_fmt.unwrap();
        txt_fmt.add_element("First line!").unwrap();
        txt_fmt.add_newline();
        txt_fmt
            .add_element(TextElement::from("Second line!").with_indent_level(1))
            .unwrap();
        txt_fmt
            .add_element(TextElement::from("No longer fits second line!").with_indent_level(1))
            .unwrap();
        assert_eq!(
            txt_fmt.to_string(),
            "First line!\n    Second line!No\n    longer fits second\n    line!".to_string()
        );
    }
}

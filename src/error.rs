use nabu::error::NabuError;
use nemesis::NemesisError;

pub mod exit_codes {
    #[expect(dead_code, reason = "For completeness sake")]
    /// Exit code for OK
    pub const EXIT_OK: i32 = 0;
    /// Exit code for any general error
    pub const EXIT_ERR: i32 = 1;
    /// Exit code if the lockfile is present
    pub const EXIT_LOCKED: i32 = 2;
    /// Exit code if the usage is incorrect.
    ///
    /// # NOTE
    /// When using this code, add some information about the correct usage.
    pub const EXIT_USAGE: i32 = 3;
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArgosError {
    Environment(String),
    SetupProcess(String),
    SetupRepoConfig(String),
    IntegrateRepo(String),
    IntegrateRepoTest(String),
    IntegrateRepoLicense(String),
    Clean(String),
    Cli(String),
    Json(String),
    Git(String),
    XffValue(String),
    Xff(String),
}

impl std::fmt::Display for ArgosError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgosError::Environment(e) => write!(f, "Environment Error: {e}"),
            ArgosError::SetupProcess(e) => write!(f, "Setup Process Error: {e}"),
            ArgosError::SetupRepoConfig(e) => write!(f, "Setup Repo Config Error: {e}"),
            ArgosError::IntegrateRepo(e) => write!(f, "Integrate Repo Error: {e}"),
            ArgosError::Clean(e) => write!(f, "Cleaning Error: {e}"),
            ArgosError::IntegrateRepoTest(e) => write!(f, "Integrate Repo Test Error: {e}"),
            ArgosError::IntegrateRepoLicense(e) => {
                write!(f, "Integrate Repo License Error: {e}")
            }
            ArgosError::Json(e) => write!(f, "JSON Error: {e}"),
            ArgosError::Cli(e) => write!(f, "Cli Error: {e}"),
            ArgosError::Git(e) => write!(f, "Git Error: {e}"),
            ArgosError::XffValue(e) => write!(f, "XFF Value Error: {e}"),
            ArgosError::Xff(e) => write!(f, "XFF Error: {e}"),
        }
    }
}

// Assumes that only mawu returns nemesis directly (of course all my libs are slowly transitioning
// to using nemesis, but should work for now without refactoring the entire error handling to be
// nemesis based)
impl From<NemesisError> for ArgosError {
    fn from(e: NemesisError) -> Self {
        ArgosError::Json(e.to_string())
    }
}

impl From<NabuError> for ArgosError {
    fn from(e: NabuError) -> Self {
        ArgosError::Xff(e.to_string())
    }
}

impl std::error::Error for ArgosError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}

pub type ArgosResult<T> = std::result::Result<T, ArgosError>;

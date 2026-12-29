//! Profile storage callbacks used by the desktop.
use openrustygb_domain::DeviceProfile;
/// Storage for named lighting and local peripheral profiles.
///
/// Every function runs on a worker thread and must not touch a device. Calls can overlap:
/// `list` runs beside the others, and a call the user stopped waiting for keeps running.
/// Errors are shown to the user after "Could not …:".
#[derive(Clone, Copy, Debug)]
pub struct ProfileStore {
    /// Names of the saved profiles, in any order. No profiles is `Ok`, not an error.
    pub list: fn() -> Result<Vec<String>, String>,
    /// Lighting plus optional device settings for one listed profile.
    pub load: fn(&str) -> Result<DeviceProfile, String>,
    /// Create a profile. It must fail when the name is taken: the window checks its own
    /// list first, but that list can be out of date.
    pub save: fn(&str, DeviceProfile) -> Result<(), String>,
}

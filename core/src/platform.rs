/// The platform of the Flash Player whose behaviour to match where it
/// differs between platforms.
#[derive(Copy, Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum PlayerPlatform {
    Windows,
    Linux,
    MacOs,
}

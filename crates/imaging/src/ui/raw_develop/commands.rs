//! The workspace's keys, in its command scope.

use craft_ui::contract::CommandSet;

/// The keys of the RAW Develop workspace. The clipping warnings are the scope's own commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, CommandSet)]
#[command(prefix = "rawDevelop", scope = "rawDevelop")]
#[non_exhaustive]
pub enum RawDevelopCommands {
    /// Shows the picture before the settings while held.
    #[command(modal = "in_dialogs", label = "Before", kind = "momentary", default = "Y")]
    Before,
    /// The White Balance tool: a click sets Temperature and Tint so that the pixel is grey.
    #[command(modal = "in_dialogs", label = "White Balance Tool", default = "I")]
    WhiteBalanceTool,
    /// The Crop tool, while a raw is being opened.
    #[command(modal = "in_dialogs", label = "Crop Tool", default = "C")]
    CropTool,
    /// Every raw of the filmstrip picked.
    #[command(modal = "in_dialogs", label = "Select All Raws", default = "Cmd+A")]
    SelectAll,
    /// Keeps the shown raw's settings to paste.
    #[command(modal = "in_dialogs", label = "Copy Settings", default = "Cmd+Alt+C")]
    CopySettings,
    /// The copied settings on the shown raw and the other picked raws.
    #[command(modal = "in_dialogs", label = "Paste Settings", default = "Cmd+Alt+V")]
    PasteSettings,
    /// The shown raw's settings on the other picked raws.
    #[command(modal = "in_dialogs", label = "Sync Settings", default = "Cmd+Alt+S")]
    SyncSettings,
    /// The before and after layout: Off, Side by Side, Split, in turn.
    #[command(modal = "in_dialogs", label = "Before and After Layout", default = "Q")]
    Compare,
    /// The before and after pictures change sides.
    #[command(modal = "in_dialogs", label = "Swap Before and After", default = "Shift+Q")]
    SwapCompare,
    /// The picked raws rated one star (two … five for the next ones).
    #[command(modal = "in_dialogs", label = "Rate 1 Star", default = "1")]
    Rate1,
    /// Two stars.
    #[command(modal = "in_dialogs", label = "Rate 2 Stars", default = "2")]
    Rate2,
    /// Three stars.
    #[command(modal = "in_dialogs", label = "Rate 3 Stars", default = "3")]
    Rate3,
    /// Four stars.
    #[command(modal = "in_dialogs", label = "Rate 4 Stars", default = "4")]
    Rate4,
    /// Five stars.
    #[command(modal = "in_dialogs", label = "Rate 5 Stars", default = "5")]
    Rate5,
    /// The picked raws' rating taken off.
    #[command(modal = "in_dialogs", label = "Clear Rating", default = "0")]
    Unrate,
    /// The picked raws marked rejected, or unmarked when they all are.
    #[command(modal = "in_dialogs", label = "Mark Rejected", default = "X")]
    Reject,
    /// The picked raws labelled red, or the label taken off when they all are.
    #[command(modal = "in_dialogs", label = "Red Label", default = "6")]
    LabelRed,
    /// Yellow.
    #[command(modal = "in_dialogs", label = "Yellow Label", default = "7")]
    LabelYellow,
    /// Green.
    #[command(modal = "in_dialogs", label = "Green Label", default = "8")]
    LabelGreen,
    /// Blue.
    #[command(modal = "in_dialogs", label = "Blue Label", default = "9")]
    LabelBlue,
    /// The sampler tool.
    #[command(modal = "in_dialogs", label = "Color Sampler Tool", default = "S")]
    SamplerTool,
    /// The hand tool.
    #[command(modal = "in_dialogs", label = "Hand Tool", default = "H")]
    Hand,
    /// The zoom tool.
    #[command(modal = "in_dialogs", label = "Zoom Tool", default = "Z")]
    Zoom,
    /// The app's preferences of raws, from the title bar's gear.
    #[command(modal = "in_dialogs", label = "Raw Preferences…")]
    Preferences,
    /// The app's window, which the workspace fills, takes the whole screen, or goes back to its size.
    #[command(modal = "in_dialogs", label = "Full Window")]
    FullWindow,
}

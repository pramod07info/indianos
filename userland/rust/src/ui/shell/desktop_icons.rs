//! Shell cues supplement text; they never select an action or own a hitbox.
#[path = "desktop_icon_masks.rs"]
mod masks;
pub(super) use masks::Icon;
use super::{dock_quick, display_tools, help, session_panel, CommandRefine, CommandTarget,
    LauncherAction, Organize, OrganizerPage, SceneRow, SettingsPage, StudioAction};

const SIZE: i32 = 12;

/// Reserve space for an icon only if the existing label, clear gap, and
/// right inset all fit. Keep the old label position and hitbox.
pub(super) fn trailing(label_x: i32, count: usize, right: i32) -> Option<i32> {
    let label_end = label_x + count.min(36) as i32 * 12;
    let icon_left = right - SIZE;
    (label_end + 4 <= icon_left).then_some(icon_left)
}

pub(super) fn draw(row: &mut SceneRow<'_>, x: i32, top: i32, icon: Icon, ink: u32) {
    let y = row.y - top;
    if !(0..SIZE).contains(&y) {
        return;
    }
    let mut mask = masks::MASKS[icon as usize][y as usize];
    while mask != 0 {
        let bit = mask.trailing_zeros();
        row.fill(x + bit as i32, row.y, 1, 1, ink);
        mask &= mask - 1;
    }
}

pub(super) fn app(slot: usize) -> Icon {
    if slot == 0 { Icon::Files } else { Icon::Terminal }
}

pub(super) fn settings(page: SettingsPage) -> Icon {
    use display_tools::Page as D;
    match page {
        SettingsPage::Home => Icon::Settings,
        SettingsPage::Accessibility => Icon::Access,
        SettingsPage::Display | SettingsPage::ScreenCheck(_) => Icon::Display,
        SettingsPage::LayoutGuide => Icon::Tile,
        #[cfg(not(feature="slint-about"))]
        SettingsPage::LayoutDetails | SettingsPage::LayoutGaps => Icon::Bounds,
        SettingsPage::DisplayTools(D::Home) => Icon::Tools,
        SettingsPage::DisplayTools(D::Grid) => Icon::Grid,
        SettingsPage::DisplayTools(D::Spotlight) => Icon::Spotlight,
        SettingsPage::DisplayTools(D::WorkArea) => Icon::Bounds,
        SettingsPage::DisplayTools(D::Overlap) => Icon::Overlap,
        #[cfg(not(feature="slint-about"))]
        SettingsPage::DisplayTools(D::OverlapDetails) => Icon::Overlap,
        #[cfg(not(feature="slint-about"))]
        SettingsPage::DisplayTools(D::WorkspaceUsage) => Icon::Bounds,
        #[cfg(not(feature="slint-about"))]
        SettingsPage::DisplayTools(D::Presets|D::Review(_)) => Icon::Tools,
        #[cfg(not(feature="slint-about"))]
        SettingsPage::DisplayTools(D::RedoReview) => Icon::Redo,
        #[cfg(not(feature="slint-about"))]
        SettingsPage::DisplayTools(D::UndoReview) => Icon::Undo,
        SettingsPage::Shortcuts => Icon::Keyboard,
        SettingsPage::About => Icon::Info,
        SettingsPage::AboutScope => Icon::Shield,
        SettingsPage::AboutSupport => Icon::Guide,
        SettingsPage::Guide(p) => guide(p),
        SettingsPage::Utilities => Icon::Tools,
        SettingsPage::Calculator | SettingsPage::DecimalCalculator | SettingsPage::DecimalHistory(_) | SettingsPage::CalculatorHistory(_) => Icon::Calculator,
        SettingsPage::Converter => Icon::Converter,
        SettingsPage::Capacity => Icon::DataSize,
    }
}

fn guide(page: help::Page) -> Icon {
    match page {
        help::Page::Start | help::Page::Course => Icon::Guide,
        help::Page::CourseIndex(_) | help::Page::CourseReset => Icon::Guide,
        help::Page::Practice(_) => Icon::Keyboard,
        help::Page::Status => Icon::Status,
        help::Page::Access => Icon::Access,
        #[cfg(not(feature="slint-about"))] help::Page::AccessDetail => Icon::Access,
        #[cfg(not(feature="slint-about"))] help::Page::KeyGuide(_) => Icon::Keyboard,
        #[cfg(not(feature="slint-about"))] help::Page::HindiPilot => Icon::Files,
    }
}

pub(super) fn organizer(page: OrganizerPage) -> Icon {
    match page {
        OrganizerPage::Home | OrganizerPage::Visibility => Icon::Windows,
        OrganizerPage::Placement | OrganizerPage::PlacementPreview | OrganizerPage::PlacementMap | OrganizerPage::PairFit | OrganizerPage::PairMap | OrganizerPage::FocusMode => Icon::Bounds,
        OrganizerPage::Memory => Icon::Save,
        OrganizerPage::Review | OrganizerPage::SavedMap => Icon::Compare,
        OrganizerPage::Precision => Icon::Move,
        OrganizerPage::Alignment | OrganizerPage::DragSettings => Icon::Align,
    }
}

fn organize(action: Organize) -> Icon {
    match action {
        Organize::Target(slot) | Organize::SetVisibility(slot,_) => app(slot),
        Organize::Page(p) => organizer(p),
        Organize::Place(..) | Organize::PreviewPick(..) | Organize::PreviewPair(_) => Icon::Bounds,
        Organize::Cascade | Organize::PreviewCascade | Organize::Reveal => Icon::Windows,
        Organize::Swap | Organize::PreviewSwap => Icon::Compare,
        Organize::MapFree => Icon::Compare,
        Organize::Save => Icon::Save,
        Organize::Apply | Organize::PreviewApply => Icon::Check,
        #[cfg(not(feature="slint-about"))]
        Organize::ApplyWindow(_) => Icon::Check,
        Organize::PreviewFocus(slot) => app(slot),
        Organize::ApplyFocus => Icon::Check,
        Organize::RestoreFocus => Icon::Undo,
        Organize::ForgetFocus => Icon::Erase,
        Organize::Forget => Icon::Erase,
        Organize::Undo | Organize::VisibilityReplay(false) => Icon::Undo,
        #[cfg(not(feature="slint-about"))]
        Organize::UndoSavedEdit => Icon::Undo,
        #[cfg(not(feature="slint-about"))]
        Organize::RedoSavedEdit => Icon::Redo,
        Organize::Redo | Organize::VisibilityReplay(true) => Icon::Redo,
        Organize::Close => Icon::Close,
        Organize::Return => Icon::Back,
        Organize::Nudge(..) => Icon::Move,
        Organize::Step(_) => Icon::Focus,
        Organize::Align(_) => Icon::Align,
        Organize::Center(_) => Icon::Center,
        #[cfg(not(feature="slint-about"))]
        Organize::SnapAxis(_) | Organize::ToggleDragSnap | Organize::CycleDragStrength | Organize::CycleDragScope | Organize::CycleDragAxis => Icon::Align,
        Organize::ToggleDragLock(_) => Icon::Pin,
        Organize::ResetDrag => Icon::Reset,
    }
}

fn power(option: session_panel::Power) -> Icon {
    match option {
        session_panel::Power::End => Icon::Logout,
        session_panel::Power::Restart => Icon::Restart,
        session_panel::Power::Off => Icon::Power,
    }
}

fn session(action: session_panel::Action) -> Icon {
    use session_panel::{Action as A, Topic as T};
    match action {
        A::Select(p) => power(p),
        A::Read(T::End) => Icon::Logout,
        A::Read(T::Restart) => Icon::Restart,
        A::Read(T::Off) => Icon::Power,
        A::Read(T::Input) => Icon::Shield,
        A::Back | A::Return => Icon::Back,
        A::Cancel | A::Disarm => Icon::Close,
        A::Arm => Icon::Shield,
        A::Guide => Icon::Guide,
    }
}

fn command(target: CommandTarget) -> Icon {
    match target {
        CommandTarget::Files => Icon::Files,
        CommandTarget::Terminal => Icon::Terminal,
        CommandTarget::Notes => Icon::Guide,
        CommandTarget::Settings => Icon::Settings,
        CommandTarget::Appearance => Icon::Appearance,
        CommandTarget::Accessibility => Icon::Access,
        CommandTarget::Display => Icon::Display,
        CommandTarget::Shortcuts => Icon::Keyboard,
        CommandTarget::About => Icon::Info,
        CommandTarget::Organizer => Icon::Windows,
        CommandTarget::Status => Icon::Status,
        CommandTarget::WindowGuide => Icon::Tile,
        CommandTarget::ScreenCheck => Icon::Display,
        CommandTarget::LayoutReview => Icon::Compare,
        CommandTarget::Checkpoint => Icon::Status,
        CommandTarget::ThemeStudio | CommandTarget::ThemeRecipes => Icon::Appearance,
        CommandTarget::DesktopTour => Icon::Keyboard,
        CommandTarget::AccessTools => Icon::Access,
        CommandTarget::DisplayTools => Icon::Display,
        CommandTarget::WindowOverlap => Icon::Windows,
        CommandTarget::Calculator | CommandTarget::DecimalMode | CommandTarget::UnitConversions => Icon::Calculator,
        CommandTarget::Converter => Icon::Converter,
        CommandTarget::Capacity => Icon::DataSize,
        CommandTarget::DockQuick => Icon::Apps,
        CommandTarget::DockPins => Icon::Pin,
        CommandTarget::HindiLabels => Icon::Guide,
        CommandTarget::SessionChanges => Icon::Status,
        CommandTarget::FocusLayout => Icon::Focus,
        CommandTarget::WindowVisibility => Icon::Windows,
    }
}

pub(super) fn quick(action: dock_quick::Action, minimized: bool, floating: bool) -> Icon {
    use dock_quick::Action as Q;
    match action {
        Q::Apps => Icon::Apps,
        Q::Search => Icon::Search,
        Q::Appearance => Icon::Appearance,
        Q::Focus(1) => Icon::Files,
        Q::Focus(_) if minimized => Icon::Restore,
        Q::Focus(_) => Icon::Terminal,
        Q::Place(..) => Icon::Move,
        Q::Tile if floating => Icon::Restore,
        Q::Tile => Icon::Tile,
        Q::Minimize => Icon::Collapse,
        Q::Settings => Icon::Settings,
        Q::Access => Icon::Access,
        Q::Display => Icon::Display,
        Q::Help => Icon::Guide,
        Q::Tools => Icon::Apps,
        #[cfg(not(feature="slint-about"))]
        Q::Recent => Icon::Search,
        #[cfg(not(feature="slint-about"))]
        Q::Favorites => Icon::Pin,
        Q::FocusLayout => Icon::Focus,
        Q::WindowVisibility => Icon::Windows,
        #[cfg(not(feature="slint-about"))]
        Q::Status => Icon::Status,
        Q::Calculator | Q::DecimalMode | Q::UnitConversions => Icon::Calculator,
        Q::Converter => Icon::Converter,
        Q::Capacity => Icon::DataSize,
    }
}

pub(super) fn choice(action: LauncherAction, indexed: Option<CommandTarget>) -> Option<Icon> {
    use help::Action as H;
    use LauncherAction as A;
    use StudioAction as S;
    Some(match action {
        A::Focus(1) => Icon::Files,
        A::Focus(_) => Icon::Terminal,
        A::Notes => Icon::Guide,
        A::UtilityHub | A::Calculator(_) | A::DecimalCalculator(_) | A::DecimalMode(_) | A::DecimalHistory(_) | A::CalculatorHistory(_) | A::Converter(_) | A::Capacity(_) => return None, // The narrow keypad reserves its complete label lane.
        A::Appearance => Icon::Appearance,
        A::Theme(_) => return None, // Preserve the three existing swatches.
        A::Back | A::SearchBack | A::SettingsBack => Icon::Back,
        A::Revert => Icon::Undo,
        A::Reset | A::ResetAccess => Icon::Reset,
        A::SearchClear => Icon::Erase,
        A::SearchRecoverEdit => return None,
        A::Settings(p) => settings(p),
        A::DisplayTool(a) => match a {
            #[cfg(not(feature="slint-about"))]
            display_tools::Action::Grid16 => Icon::Grid,
            display_tools::Action::GridOff | display_tools::Action::Grid32 |
            display_tools::Action::Grid64 => Icon::Grid,
            display_tools::Action::SpotlightOff | display_tools::Action::SpotlightOn => Icon::Spotlight,
            display_tools::Action::WorkAreaOff | display_tools::Action::WorkAreaOn => Icon::Bounds,
            #[cfg(not(feature="slint-about"))]
            display_tools::Action::ResetAll => Icon::Reset,
            #[cfg(not(feature="slint-about"))]
            display_tools::Action::UndoReset => Icon::Undo,
            #[cfg(not(feature="slint-about"))]
            display_tools::Action::RedoReset => Icon::Redo,
            #[cfg(not(feature="slint-about"))]
            display_tools::Action::ApplyPreset(_) => Icon::Tools,
        },
        A::SettingsClose => Icon::Close,
        A::Setting(super::HIGH_CONTRAST) => Icon::Contrast,
        A::Setting(super::WIDE_POINTER | super::MONO_POINTER) => Icon::Pointer,
        A::Setting(super::STRONG_FOCUS) => Icon::Focus,
        A::Setting(super::FLAT_WALLPAPER) => Icon::Appearance,
        A::Setting(_) => Icon::Access,
        A::WindowLayout => Icon::Tile,
        A::CenterWindow => Icon::Center,
        A::ShowTerminal => Icon::Restore,
        #[cfg(not(feature="slint-about"))]
        A::ShowFiles => Icon::Restore,
        A::Help(h) => match h {
            H::Open(p) => guide(p),
            H::Home | H::CourseBack => Icon::Back,
            H::Apps => Icon::Apps,
            H::Search => Icon::Search,
            H::Target | H::Demo => Icon::Focus,
            H::Restart | H::Reset => Icon::Reset,
            #[cfg(not(feature="slint-about"))]
            H::ConfirmReset => Icon::Reset,
            #[cfg(not(feature="slint-about"))]
            H::CancelReset => Icon::Back,
            #[cfg(not(feature="slint-about"))]
            H::UndoReset => Icon::Undo,
            H::Previous => Icon::Previous,
            H::Next | H::SkipUnread => Icon::Next,
            H::Course | H::Read | H::Expand | H::IndexOpen | H::Lesson(_) => Icon::Guide,
            H::IndexPage(_,false) => Icon::Next,
            H::IndexPage(_,true) => Icon::Previous,
            H::AppsTourBack | H::IndexBack | H::KeyGuideBack | H::AccessDetailBack | H::HindiPilotBack => Icon::Back,
            H::HindiAppsToggle => Icon::Palette,
            H::HindiTitlesToggle => Icon::Windows,
            H::InspectStatus => Icon::Status,
        },
        A::CommandSlot(_) | A::RecentSlot(_) | A::FavoriteSlot(_) => command(indexed?),
        A::RecentOpen | A::FavoriteOpen | A::SearchViews | A::SearchCommands | A::RecentRestoreReview | A::QueryOpen | A::QuerySlot(_) => Icon::Search,
        A::QueryBack => Icon::Back,
        A::QueryClear => Icon::Erase,
        A::QueryUndo => Icon::Undo,
        A::RecentBack | A::FavoriteBack | A::RecentRemoveCancel | A::RecentRestoreCancel => Icon::Back,
        A::RecentClear | A::RecentRemove | A::FavoriteClear | A::RecentForget => Icon::Erase,
        A::RecentRestore | A::FavoriteUndo | A::FavoriteOrderUndo => Icon::Undo,
        A::FavoriteToggle => Icon::Pin,
        A::FavoriteFirst | A::FavoriteOrder | A::FavoriteShift(_) => Icon::Move,
        A::FavoriteOrderBack => Icon::Back,
        A::CommandReviewToggle => Icon::Search,
        A::CommandReviewBack => Icon::Back,
        A::CommandReviewOpen => Icon::Next,
        A::CommandPinRoute | A::CommandPinSlot(_) => Icon::Save,
        A::CommandPinCancel => Icon::Back,
        A::CommandPage(true) => Icon::Next,
        A::CommandPage(false) => Icon::Previous,
        A::CommandRefine(a) => match a {
            CommandRefine::Reset => Icon::Reset,
            CommandRefine::UndoClear => Icon::Undo,
            CommandRefine::RecoverRules => Icon::Undo,
            CommandRefine::First => Icon::Previous,
            CommandRefine::Last => Icon::Next,
            _ => Icon::Filter,
        },
        A::Studio(a) => match a {
            S::Open | S::Style | S::Recipes => Icon::Palette,
            S::Gallery | S::GalleryTheme(_) | S::PreviewGallery => Icon::Gallery,
            S::ShowBaseline | S::Swap | S::SwapRecipes => Icon::Compare,
            S::Pin => Icon::Pin,
            S::AccentPick(_)=>return None,
            S::AccentGallery=>Icon::Gallery,
            S::AccentUse=>Icon::Next,
            S::AccentCancel|S::AccentInfoBack=>Icon::Back,
            S::AccentInfo|S::StyleHistory=>Icon::Palette,
            S::StyleHistoryBack|S::StyleCompareBack=>Icon::Back,
            S::StyleCompare=>Icon::Palette,
            S::StyleUndo|S::StyleRedo|S::AppliedUndo|S::AppliedRedo=>Icon::Undo,
            S::AppliedHistory|S::AppliedPreview=>Icon::Compare,
            S::AppliedHistoryBack=>Icon::Back,
            S::Previous | S::AccentBack => Icon::Previous,
            S::Next | S::AccentNext => Icon::Next,
            S::Back | S::WorkshopBack => Icon::Back,
            S::ApplyTheme | S::ApplyStyle | S::ApplyRecipe | S::UseCandidate => Icon::Check,
            S::ResetTheme | S::ResetStyle => Icon::Reset,
            S::ClearRecipe => Icon::Erase,
            S::CancelStyle | S::StopRecipe => Icon::Close,
            S::CaptureApplied | S::CaptureDraft => Icon::Save,
            S::Wallpaper | S::Chrome | S::Dock => Icon::Appearance,
            S::Group => Icon::Filter,
            S::Inspect | S::Slot(_) | S::PreviewRecipe | S::EditRecipe => Icon::Palette,
            #[cfg(not(feature="slint-about"))]
            S::RecipeRecovery | S::Contrast | S::CompareRecipes | S::RecipeTokens => Icon::Compare,
            #[cfg(not(feature="slint-about"))]
            S::ContrastBack | S::ContrastDetailBack | S::ContrastSummaryBack | S::ContrastDeltaBack | S::CompareRecipesBack | S::RecipeTokensBack => Icon::Back,
            #[cfg(not(feature="slint-about"))]
            S::ContrastRole(_) | S::ContrastSummary | S::ContrastDelta | S::ContrastLowest(_) | S::ContrastStep(_) => return None,
            #[cfg(not(feature="slint-about"))]
            S::UndoRecipes => Icon::Previous,
            #[cfg(not(feature="slint-about"))]
            S::RedoRecipes => Icon::Next,
            #[cfg(not(feature="slint-about"))]
            S::ForgetRecovery => Icon::Erase,
            #[cfg(not(feature="slint-about"))]
            S::RecoveryBack => Icon::Back,
        },
        A::OpenOrganizer => Icon::Windows,
        A::OrganizerAction(a) => organize(a),
        A::Session(a) => session(a),
    })
}

#[cfg(test)]
#[path = "desktop_icons_tests.rs"]
mod tests;

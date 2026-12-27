//! Transactional, memory-only Appearance previews for the native shell.
use super::{LauncherAction,LauncherChoice,SceneRow,ShellPalette,ShellTheme,Rgb};
use super::ShellTheme::*;

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) enum Page { Compare, Style, Recipes, Gallery, #[cfg(not(feature="slint-about"))] RecipeRecovery }
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Action {
 Open, Previous, Next, Inspect, ShowBaseline, Pin, Swap, ApplyTheme, ResetTheme, Back, Style,
 AccentBack, AccentNext, Wallpaper, Chrome, Dock, ResetStyle, ApplyStyle, CancelStyle,
 Recipes, Gallery, WorkshopBack, Slot(usize), CaptureApplied, CaptureDraft, PreviewRecipe, ApplyRecipe, ClearRecipe, SwapRecipes, EditRecipe, StopRecipe, Group, GalleryTheme(usize), PreviewGallery, UseCandidate,
 #[cfg(not(feature="slint-about"))] RecipeRecovery,
 #[cfg(not(feature="slint-about"))] UndoRecipes,
 #[cfg(not(feature="slint-about"))] RedoRecipes,
 #[cfg(not(feature="slint-about"))] ForgetRecovery,
 #[cfg(not(feature="slint-about"))] RecoveryBack,
}
use self::Action::*;

#[derive(Clone,Copy,Default,PartialEq,Eq)]
pub(super) struct StyleSpec { accent:u8, wallpaper:u8, crisp:bool, quiet_dock:bool }
impl StyleSpec {
 pub(super) fn palette(self,palette:&mut ShellPalette){
  match self.wallpaper{
   1=>core::mem::swap(&mut palette.top,&mut palette.bottom),
   2=>palette.bottom=palette.top,
   _=>(),
  }
  if self.crisp{palette.unfocused=palette.title;}
  if self.quiet_dock{palette.dock=palette.shell;}
 }
 pub(super) fn accent(self)->Rgb{
  match self.accent{1=>(105,215,193),2=>(234,127,183),3=>(148,188,253),_=>(247,159,60)}
 }
}
const THEMES:[ShellTheme;6]=[CrystalLight,CrystalDark,MinimalPearl,AuroraNature,PrismNight,WorkgridFocus];
fn turn(theme:ShellTheme,back:bool)->ShellTheme{
 let index=THEMES.iter().position(|&t|t==theme).unwrap_or(0);
 THEMES[(index+if back{5}else{1})%6]
}
pub(super) fn theme_name(theme:ShellTheme)->&'static [u8]{
 match theme{CrystalLight=>b"LIGHT",CrystalDark=>b"DARK",MinimalPearl=>b"PEARL",AuroraNature=>b"AURORA",PrismNight=>b"PRISM",WorkgridFocus=>b"FOCUS"}
}

#[derive(Clone,Copy,PartialEq,Eq)]
struct Recipe { theme:ShellTheme, style:StyleSpec }
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,Default)]
pub(super) struct RecipeShelf {
 slots:[Option<Recipe>;2], undo:Option<[Option<Recipe>;2]>, redo:Option<[Option<Recipe>;2]>,
}
#[cfg(not(feature="slint-about"))]
impl RecipeShelf {
 fn change(&mut self,before:[Option<Recipe>;2],after:[Option<Recipe>;2]){
  if before!=after{self.undo=Some(before);self.redo=None;}
  self.slots=after;
 }
 fn undo(&mut self)->Option<[Option<Recipe>;2]>{
  let prior=self.undo.take()?;self.redo=Some(self.slots);self.slots=prior;Some(prior)
 }
 fn redo(&mut self)->Option<[Option<Recipe>;2]>{
  let next=self.redo.take()?;self.undo=Some(self.slots);self.slots=next;Some(next)
 }
}
const LIGHT:[ShellTheme;3]=[CrystalLight,MinimalPearl,AuroraNature];
const DARK:[ShellTheme;3]=[CrystalDark,PrismNight,WorkgridFocus];
#[derive(Clone,Copy)]
pub(super) struct Studio{
 pub(super) page:Page, baseline:ShellTheme, candidate:ShellTheme, inspect:bool, baseline_on:bool, draft:StyleSpec,
 recipes:[Option<Recipe>;2], slot:usize, preview:Option<Recipe>, dark:bool, selection:usize, gallery_preview:bool,
 #[cfg(not(feature="slint-about"))] shelf:RecipeShelf,
}
impl Studio{
 pub(super) fn new(theme:ShellTheme,style:StyleSpec)->Self{
  Self{page:Page::Compare,baseline:theme,candidate:turn(theme,false),inspect:false,baseline_on:false,draft:style,recipes:[None;2],slot:0,preview:None,dark:false,selection:0,gallery_preview:false,#[cfg(not(feature="slint-about"))] shelf:RecipeShelf::default()}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn restore_shelf(&mut self,shelf:RecipeShelf){self.recipes=shelf.slots;self.shelf=shelf;}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn saved_shelf(self)->RecipeShelf{self.shelf}
 pub(super) fn shown_theme(self,applied:ShellTheme)->ShellTheme{
  if self.page==Page::Recipes{self.preview.map_or(applied,|r|r.theme)}
  else if self.page==Page::Gallery&&self.gallery_preview{self.gallery_theme()}
  else if self.page==Page::Compare&&self.inspect{self.candidate}
  else if self.page==Page::Compare&&self.baseline_on{self.baseline}else{applied}
 }
 pub(super) fn shown_style(self,applied:StyleSpec)->StyleSpec{
  if self.page==Page::Recipes{self.preview.map_or(applied,|r|r.style)}else if self.page==Page::Style{self.draft}else{applied}
 }
 fn gallery_theme(self)->ShellTheme{(if self.dark{DARK}else{LIGHT})[self.selection]}
 pub(super) fn enabled(self,a:Action)->bool{
  match a{
   PreviewRecipe|ApplyRecipe|ClearRecipe|EditRecipe=>self.recipes[self.slot].is_some(),
   SwapRecipes=>self.recipes.iter().any(Option::is_some),StopRecipe=>self.preview.is_some(),
   #[cfg(not(feature="slint-about"))] UndoRecipes=>self.shelf.undo.is_some(),
   #[cfg(not(feature="slint-about"))] RedoRecipes=>self.shelf.redo.is_some(),
   #[cfg(not(feature="slint-about"))] ForgetRecovery=>self.shelf.undo.is_some()||self.shelf.redo.is_some(),
   _=>true,
  }
 }
 pub(super) fn action(&mut self,action:Action,theme:&mut ShellTheme,applied:&mut StyleSpec){
  if !self.enabled(action){return;}
  #[cfg(not(feature="slint-about"))] let before=self.recipes;
  match action{
   #[cfg(not(feature="slint-about"))] RecipeRecovery=>{self.preview=None;self.page=Page::RecipeRecovery;},
   #[cfg(not(feature="slint-about"))] RecoveryBack=>{self.page=Page::Recipes;},
   #[cfg(not(feature="slint-about"))] UndoRecipes=>{if let Some(slots)=self.shelf.undo(){self.recipes=slots;self.preview=None;}},
   #[cfg(not(feature="slint-about"))] RedoRecipes=>{if let Some(slots)=self.shelf.redo(){self.recipes=slots;self.preview=None;}},
   #[cfg(not(feature="slint-about"))] ForgetRecovery=>{self.shelf.undo=None;self.shelf.redo=None;},
   Recipes=>{self.page=Page::Recipes;self.preview=None;},
   Gallery=>{self.page=Page::Gallery;self.gallery_preview=false;},
   WorkshopBack=>{self.preview=None;self.gallery_preview=false;self.page=Page::Style;},
   Slot(slot)=>{self.slot=slot.min(1);self.preview=None;},
   CaptureApplied=>{self.recipes[self.slot]=Some(Recipe{theme:*theme,style:*applied});self.preview=None;},
   CaptureDraft=>{self.recipes[self.slot]=Some(Recipe{theme:self.candidate,style:self.draft});self.preview=None;},
   PreviewRecipe=>self.preview=self.recipes[self.slot],
   StopRecipe=>self.preview=None,
   ApplyRecipe=>{if let Some(recipe)=self.recipes[self.slot]{*theme=recipe.theme;*applied=recipe.style;self.draft=recipe.style;self.baseline=recipe.theme;self.candidate=recipe.theme;self.preview=None;}},
   ClearRecipe=>{self.recipes[self.slot]=None;self.preview=None;},
   SwapRecipes=>{self.recipes.swap(0,1);self.preview=None;},
   EditRecipe=>{if let Some(recipe)=self.recipes[self.slot]{self.draft=recipe.style;self.candidate=recipe.theme;self.preview=None;self.page=Page::Style;}},
   Group=>{self.dark=!self.dark;self.selection=0;self.gallery_preview=false;},
   GalleryTheme(slot)=>self.selection=slot.min(2),
   PreviewGallery=>self.gallery_preview=!self.gallery_preview,
   UseCandidate=>{self.candidate=self.gallery_theme();self.gallery_preview=false;self.page=Page::Compare;},
   Previous=>self.candidate=turn(self.candidate,true),
   Next=>self.candidate=turn(self.candidate,false),
   Inspect=>{self.inspect=!self.inspect;self.baseline_on=false;},
   ShowBaseline=>{self.baseline_on=!self.baseline_on;self.inspect=false;},
   Pin=>self.baseline=self.candidate,
   Swap=>core::mem::swap(&mut self.baseline,&mut self.candidate),
   ApplyTheme=>{*theme=self.candidate;self.baseline=self.candidate;self.inspect=false;self.baseline_on=false;},
   ResetTheme=>{self.baseline=*theme;self.candidate=turn(*theme,false);self.inspect=false;self.baseline_on=false;},
   Style=>{self.page=Page::Style;self.inspect=false;self.baseline_on=false;self.draft=*applied;},
   AccentBack=>self.draft.accent=(self.draft.accent+3)%4,
   AccentNext=>self.draft.accent=(self.draft.accent+1)%4,
   Wallpaper=>self.draft.wallpaper=(self.draft.wallpaper+1)%3,
   Chrome=>self.draft.crisp=!self.draft.crisp,
   Dock=>self.draft.quiet_dock=!self.draft.quiet_dock,
   ResetStyle=>self.draft=StyleSpec::default(),
   ApplyStyle=>{*applied=self.draft;self.page=Page::Compare;},
   CancelStyle=>{self.draft=*applied;self.page=Page::Compare;},
   Open|Back=>(),
  }
  #[cfg(not(feature="slint-about"))]
  if matches!(action,CaptureApplied|CaptureDraft|ClearRecipe|SwapRecipes){self.shelf.change(before,self.recipes);}
 }
 pub(super) fn choices(self)->&'static [LauncherChoice]{
  match self.page{Page::Compare=>&COMPARE,Page::Style=>&STYLE,Page::Recipes=>RECIPES,Page::Gallery=>if self.dark{&GALLERY_DARK}else{&GALLERY_LIGHT}, #[cfg(not(feature="slint-about"))] Page::RecipeRecovery=>&RECOVERY}
 }
 pub(super) fn render(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32){
  #[cfg(not(feature="slint-about"))]
  if self.page==Page::RecipeRecovery{
   for (x,label,slots) in [(42,b"UNDO SLOTS".as_slice(),self.shelf.undo),(205,b"REDO SLOTS".as_slice(),self.shelf.redo)]{
    row.text(x,h-249,label,ink);
    if let Some(r)=slots{
     row.text(x,h-231,b"A",ink);row.text(x+20,h-231,r[0].map_or(b"EMPTY".as_slice(),|v|theme_name(v.theme)),ink);
     row.text(x,h-213,b"B",ink);row.text(x+20,h-213,r[1].map_or(b"EMPTY".as_slice(),|v|theme_name(v.theme)),ink);
    }else{row.text(x,h-231,b"NONE",ink);}
   }
   row.text(42,h-57,b"ONLY RECIPES CHANGE",ink);return;
  }
  if self.page==Page::Compare{
   for (x,theme,label) in [(42,self.baseline,b"BASELINE".as_slice()),(205,self.candidate,b"CANDIDATE".as_slice())]{
    row.text(x,h-249,label,ink);
    row.text(x,h-231,theme_name(theme),ink);
    let p=theme.palette();
    for (i,c) in [p.top,p.shell,p.button].into_iter().enumerate(){
     row.fill(x+i as i32*23,h-213,20,9,ink);
     row.fill(x+1+i as i32*23,h-212,18,7,rgb(c));
    }
   }
   let status:&[u8]=if self.inspect{b"CANDIDATE ON SCREEN"}
    else if self.baseline_on{b"BASELINE ON SCREEN"}else{b"APPLIED THEME SHOWN"};
   row.text(42,h-57,status,ink);
  }else if self.page==Page::Recipes{
   for (x,slot,title) in [(42,0,b"SLOT A".as_slice()),(205,1,b"SLOT B".as_slice())]{
    row.text(x,h-249,title,ink);
    let recipe=self.recipes[slot];
    row.text(x,h-231,recipe.map_or(b"EMPTY".as_slice(),|r|theme_name(r.theme)),ink);
    if let Some(r)=recipe{row.fill(x+74,h-230,18,7,rgb(r.style.accent()));}
   }
   row.text(42,h-57,if self.preview.is_some(){b"RECIPE PREVIEW"}else{b"RECIPES ARE TEMPORARY"},ink);
  }else if self.page==Page::Gallery{
   let t=self.gallery_theme();let p=t.palette();
   row.text(42,h-249,if self.dark{b"DARK FAMILY"}else{b"LIGHT FAMILY"},ink);
   row.text(42,h-231,theme_name(t),ink);
   for (i,color) in [p.top,p.bottom,p.shell,p.button,p.ink].into_iter().enumerate(){
    row.fill(42+i as i32*28,h-212,22,9,rgb(color));
   }
   row.text(42,h-57,if self.gallery_preview{b"GALLERY PREVIEW"}else{b"APPLIED THEME SHOWN"},ink);
  }else{
   let name:&[u8]=match self.draft.accent{1=>b"MINT",2=>b"ROSE",3=>b"SKY",_=>b"AMBER"};
   row.text(42,h-249,b"FOCUS ACCENT",ink);
   row.fill(42,h-231,16,14,rgb(self.draft.accent()));
   row.text(65,h-231,name,ink);
   row.text(205,h-249,b"WALLPAPER",ink);
   let wall:&[u8]=match self.draft.wallpaper{1=>b"REVERSE",2=>b"FLAT",_=>b"GRADIENT"};
   row.text(205,h-231,wall,ink);
   row.text(42,h-57,b"LIVE PREVIEW ONLY",ink);
  }
 }
 pub(super) fn selected(self,action:Action)->bool{
  match action{Slot(i)=>self.slot==i,GalleryTheme(i)=>self.selection==i,PreviewGallery=>self.gallery_preview,PreviewRecipe=>self.preview.is_some(),Inspect=>self.inspect,ShowBaseline=>self.baseline_on,Chrome=>self.draft.crisp,Dock=>self.draft.quiet_dock,_=>false}
 }
}

const fn c(x:i32,y:i32,a:Action,label:&'static [u8],selected:&'static [u8])->LauncherChoice{
 ((x,y,153,24),LauncherAction::Studio(a),label,selected)
}
const COMPARE:[LauncherChoice;10]=[
 c(32,195,Previous,b"PREVIOUS",b""),c(195,195,Next,b"NEXT",b""),
 c(32,168,Inspect,b"PREVIEW",b"PREVIEW ON"),c(195,168,Pin,b"PIN BASE",b""),
 c(32,141,Swap,b"SWAP",b""),c(195,141,ApplyTheme,b"APPLY THEME",b""),
 c(32,114,ResetTheme,b"RESET PAIR",b""),c(195,114,Style,b"STYLE",b""),
 c(32,87,Back,b"BACK",b""),c(195,87,ShowBaseline,b"BASE LIVE",b"BASE ON"),
];
const STYLE:[LauncherChoice;10]=[
 c(32,195,AccentBack,b"PREV ACCENT",b""),c(195,195,AccentNext,b"NEXT ACCENT",b""),
 c(32,168,Wallpaper,b"WALLPAPER",b""),c(195,168,Chrome,b"CHROME",b"CRISP ON"),
 c(32,87,Recipes,b"RECIPES",b""),c(195,87,Gallery,b"THEME BROWSE",b""),
 c(32,141,Dock,b"QUIET DOCK",b"QUIET ON"),c(195,141,ResetStyle,b"RESET STYLE",b""),
 c(32,114,CancelStyle,b"CANCEL",b""),c(195,114,ApplyStyle,b"APPLY STYLE",b""),
];

const RECIPES:&[LauncherChoice]=&[
 c(32,195,Slot(0),b"SLOT A",b"A SELECTED"),c(195,195,Slot(1),b"SLOT B",b"B SELECTED"),
 c(32,168,CaptureApplied,b"SAVE APPLIED",b""),c(195,168,CaptureDraft,b"SAVE DRAFT",b""),
 c(32,141,PreviewRecipe,b"PREVIEW",b"PREVIEW ON"),c(195,141,StopRecipe,b"STOP PREVIEW",b""),
 c(32,114,EditRecipe,b"EDIT RECIPE",b""),c(195,114,ApplyRecipe,b"APPLY RECIPE",b""),
 c(32,87,ClearRecipe,b"CLEAR SLOT",b""),c(195,87,SwapRecipes,b"SWAP SLOTS",b""),
 #[cfg(feature="slint-about")] c(32,221,WorkshopBack,b"BACK",b""),
 #[cfg(not(feature="slint-about"))] ((32,217,153,20),LauncherAction::Studio(WorkshopBack),b"BACK",b""),
 #[cfg(not(feature="slint-about"))] ((195,217,153,20),LauncherAction::Studio(RecipeRecovery),b"RECOVERY",b""),
];
#[cfg(not(feature="slint-about"))]
const RECOVERY:[LauncherChoice;4]=[
 c(32,168,UndoRecipes,b"UNDO SLOTS",b""),c(195,168,RedoRecipes,b"REDO SLOTS",b""),
 c(32,141,RecoveryBack,b"BACK",b""),c(195,141,ForgetRecovery,b"FORGET",b""),
];
const GALLERY_LIGHT:[LauncherChoice;7]=[
 c(32,195,GalleryTheme(0),b"LIGHT",b"LIGHT ON"),c(195,195,GalleryTheme(1),b"PEARL",b"PEARL ON"),
 c(32,168,GalleryTheme(2),b"AURORA",b"AURORA ON"),c(195,168,Group,b"DARK THEMES",b""),
 c(32,141,PreviewGallery,b"PREVIEW",b"PREVIEW ON"),c(195,141,UseCandidate,b"USE IN STUDIO",b""),
 c(32,114,WorkshopBack,b"BACK",b""),
];
const GALLERY_DARK:[LauncherChoice;7]=[
 c(32,195,GalleryTheme(0),b"DARK",b"DARK ON"),c(195,195,GalleryTheme(1),b"PRISM",b"PRISM ON"),
 c(32,168,GalleryTheme(2),b"FOCUS",b"FOCUS ON"),c(195,168,Group,b"LIGHT THEMES",b""),
 c(32,141,PreviewGallery,b"PREVIEW",b"PREVIEW ON"),c(195,141,UseCandidate,b"USE IN STUDIO",b""),
 c(32,114,WorkshopBack,b"BACK",b""),
];

#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn preview_pin_swap_and_apply_are_independent(){
  let mut theme=CrystalLight;
  let mut style=StyleSpec::default();
  let mut s=Studio::new(theme,style);
  s.action(Inspect,&mut theme,&mut style);
  assert!(s.shown_theme(theme)==CrystalDark&&theme==CrystalLight);
  s.action(Pin,&mut theme,&mut style);
  s.action(ShowBaseline,&mut theme,&mut style);
  assert!(s.shown_theme(theme)==CrystalDark&&theme==CrystalLight);
  s.action(Inspect,&mut theme,&mut style);
  s.action(Next,&mut theme,&mut style);
  s.action(Swap,&mut theme,&mut style);
  assert!(s.shown_theme(theme)==CrystalDark);
  s.action(ApplyTheme,&mut theme,&mut style);
  assert!(theme==CrystalDark&&!s.inspect);
  s.action(ResetTheme,&mut theme,&mut style);
  assert!(s.candidate==MinimalPearl);
 }
 #[test]
 fn workshop_transactions_separate_applied_and_preview(){
  let mut theme=CrystalLight;let mut style=StyleSpec::default();let mut s=Studio::new(theme,style);
  for a in [Style,AccentNext,Recipes,CaptureApplied,Slot(1),CaptureDraft,PreviewRecipe]{s.action(a,&mut theme,&mut style);}
  assert!(s.shown_theme(theme)==CrystalDark);
  assert_eq!(s.shown_style(style).accent(),(105,215,193));
  s.action(StopRecipe,&mut theme,&mut style);assert!(s.shown_theme(theme)==CrystalLight);
  for a in [SwapRecipes,Slot(0),EditRecipe]{s.action(a,&mut theme,&mut style);}
  assert_eq!(s.page,Page::Style);
  for a in [Recipes,ApplyRecipe]{s.action(a,&mut theme,&mut style);}
  assert!(theme==CrystalDark);assert_eq!(style.accent(),(105,215,193));
  s.action(ClearRecipe,&mut theme,&mut style);assert!(!s.enabled(ApplyRecipe));
  for a in [WorkshopBack,Gallery,Group,GalleryTheme(1),PreviewGallery]{s.action(a,&mut theme,&mut style);}
  assert!(s.shown_theme(theme)==PrismNight&&theme==CrystalDark);
  s.action(UseCandidate,&mut theme,&mut style);assert!(s.candidate==PrismNight&&theme==CrystalDark);
 }
 #[test]
 fn draft_effects_are_independent_and_cancel_is_non_destructive(){
  let mut theme=CrystalLight;
  let mut style=StyleSpec::default();
  let mut s=Studio::new(theme,style);
  for a in [Style,AccentBack,Wallpaper,Chrome,Dock]{s.action(a,&mut theme,&mut style);}
  let mut palette=theme.palette();
  let top=palette.top;
  let bottom=palette.bottom;
  s.shown_style(style).palette(&mut palette);
  assert_eq!((palette.top,palette.bottom),(bottom,top));
  assert_eq!(palette.dock,palette.shell);
  assert_eq!(palette.unfocused,palette.title);
  assert_eq!(s.shown_style(style).accent(),(148,188,253));
  assert!(!style.crisp);
  s.action(CancelStyle,&mut theme,&mut style);
  assert_eq!(s.shown_style(style).accent(),(247,159,60));
  for a in [Style,AccentNext,ApplyStyle]{s.action(a,&mut theme,&mut style);}
  assert_eq!(style.accent(),(105,215,193));
  for a in [Style,ResetStyle,ApplyStyle]{s.action(a,&mut theme,&mut style);}
  assert_eq!(style.accent(),(247,159,60));
 }
}

#[cfg(all(test,not(feature="slint-about")))]
mod recovery_tests {
 use super::*;
 #[test]
 fn recovery_controls_leave_recipe_names_and_other_targets_visible(){
  for choices in [RECIPES,&RECOVERY[..]]{
   for (i, &((x,bottom,w,h),_,label,_)) in choices.iter().enumerate(){
    assert!(x>=32&&x+w<=348&&bottom<=217);
    if choices.len()==RECOVERY.len()||bottom==217{assert!(label.len()*12<= (w-20) as usize);}
    for &((x2,b2,w2,h2),_,_,_) in &choices[i+1..]{
     assert!(x+w<=x2||x2+w2<=x||bottom-h>=b2||b2-h2>=bottom);
    }
   }
  }
 }

 #[test]
 fn recipes_restore_both_slots_atomically_without_applying_theme_or_style(){
  let mut theme=CrystalLight;let mut style=StyleSpec::default();let mut s=Studio::new(theme,style);
  for a in [Style,AccentNext,Recipes,CaptureApplied,Slot(1),CaptureDraft,SwapRecipes,RecipeRecovery]{s.action(a,&mut theme,&mut style);}
  assert!(s.recipes[0].unwrap().theme==CrystalDark);
  s.action(UndoRecipes,&mut theme,&mut style);
  assert!(s.recipes[0].unwrap().theme==CrystalLight&&s.recipes[1].unwrap().theme==CrystalDark);
  assert!(!s.enabled(UndoRecipes)&&s.enabled(RedoRecipes));
  s.action(UndoRecipes,&mut theme,&mut style);
  s.action(RedoRecipes,&mut theme,&mut style);
  assert!(s.recipes[0].unwrap().theme==CrystalDark&&s.recipes[1].unwrap().theme==CrystalLight);
  assert!(theme==CrystalLight&&style==StyleSpec::default());
  assert!(s.shown_theme(theme)==theme&&s.shown_style(style)==style);
  s.action(ForgetRecovery,&mut theme,&mut style);
  assert!(!s.enabled(UndoRecipes)&&!s.enabled(RedoRecipes));
  assert!(s.recipes[0].unwrap().theme==CrystalDark);
 }
 #[test]
 fn shelf_survives_reentry_without_preview_and_new_mutations_supersede_redo(){
  let mut theme=CrystalLight;let mut style=StyleSpec::default();let mut s=Studio::new(theme,style);
  for a in [Style,Recipes,CaptureApplied,CaptureApplied,RecipeRecovery,UndoRecipes]{s.action(a,&mut theme,&mut style);}
  assert!(s.recipes[0].is_none()&&s.enabled(RedoRecipes));
  let mut reopened=Studio::new(theme,style);
  reopened.restore_shelf(s.saved_shelf());
  assert!(reopened.page==Page::Compare&&reopened.shown_theme(theme)==theme);
  for a in [Style,Recipes,RecipeRecovery,RedoRecipes,RecoveryBack,PreviewRecipe]{reopened.action(a,&mut theme,&mut style);}
  assert!(reopened.preview.is_some()&&reopened.recipes[0].is_some());
  for a in [ClearRecipe,RecipeRecovery,UndoRecipes,RecoveryBack,Slot(1),CaptureDraft]{reopened.action(a,&mut theme,&mut style);}
  assert!(!reopened.enabled(RedoRecipes)&&reopened.enabled(UndoRecipes));
  assert!(reopened.recipes[1].unwrap().theme==CrystalDark);
  assert!(theme==CrystalLight&&style==StyleSpec::default());
 }
}

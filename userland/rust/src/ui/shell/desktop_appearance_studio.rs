//! Transactional, memory-only Appearance previews for the native shell.
use super::{LauncherAction,LauncherChoice,SceneRow,ShellPalette,ShellTheme,Rgb};
use super::ShellTheme::*;

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) enum Page { Compare, Style, Recipes, Gallery, #[cfg(not(feature="slint-about"))] AppliedHistory, #[cfg(not(feature="slint-about"))] AccentGallery, #[cfg(not(feature="slint-about"))] AccentDetail, #[cfg(not(feature="slint-about"))] StyleHistory, #[cfg(not(feature="slint-about"))] StyleCompare, #[cfg(not(feature="slint-about"))] RecipeRecovery, #[cfg(not(feature="slint-about"))] RecipeCompare, #[cfg(not(feature="slint-about"))] RecipeTokens, #[cfg(not(feature="slint-about"))] Contrast, #[cfg(not(feature="slint-about"))] ContrastDetail(u8), #[cfg(not(feature="slint-about"))] ContrastSummaryDetail(u8,bool), #[cfg(not(feature="slint-about"))] ContrastSummary, #[cfg(not(feature="slint-about"))] ContrastDelta }
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum Action {
 Open, Previous, Next, Inspect, ShowBaseline, Pin, Swap, ApplyTheme, ResetTheme, Back, Style,
 #[cfg(not(feature="slint-about"))] AppliedHistory,
 #[cfg(not(feature="slint-about"))] AppliedHistoryBack,
 #[cfg(not(feature="slint-about"))] AppliedUndo,
 #[cfg(not(feature="slint-about"))] AppliedRedo,
 #[cfg(not(feature="slint-about"))] AppliedPreview,
 AccentBack, AccentNext, Wallpaper,
 #[cfg(not(feature="slint-about"))] AccentGallery,
 #[cfg(not(feature="slint-about"))] AccentPick(u8),
 #[cfg(not(feature="slint-about"))] AccentUse,
 #[cfg(not(feature="slint-about"))] AccentCancel,
 #[cfg(not(feature="slint-about"))] AccentInfo,
 #[cfg(not(feature="slint-about"))] AccentInfoBack,
 #[cfg(not(feature="slint-about"))] StyleHistory,
 #[cfg(not(feature="slint-about"))] StyleHistoryBack,
 #[cfg(not(feature="slint-about"))] StyleCompare,
 #[cfg(not(feature="slint-about"))] StyleCompareBack,
 #[cfg(not(feature="slint-about"))] StyleUndo,
 #[cfg(not(feature="slint-about"))] StyleRedo, Chrome, Dock, ResetStyle, ApplyStyle, CancelStyle,
 Recipes, Gallery, WorkshopBack, Slot(usize), CaptureApplied, CaptureDraft, PreviewRecipe, ApplyRecipe, ClearRecipe, SwapRecipes, EditRecipe, StopRecipe, Group, GalleryTheme(usize), PreviewGallery, UseCandidate,
 #[cfg(not(feature="slint-about"))] RecipeRecovery,
 #[cfg(not(feature="slint-about"))] UndoRecipes,
 #[cfg(not(feature="slint-about"))] RedoRecipes,
 #[cfg(not(feature="slint-about"))] ForgetRecovery,
 #[cfg(not(feature="slint-about"))] RecoveryBack,
 #[cfg(not(feature="slint-about"))] CompareRecipes,
 #[cfg(not(feature="slint-about"))] CompareRecipesBack,
 #[cfg(not(feature="slint-about"))] RecipeTokens,
 #[cfg(not(feature="slint-about"))] RecipeTokensBack,
 #[cfg(not(feature="slint-about"))] Contrast,
 #[cfg(not(feature="slint-about"))] ContrastBack,
 #[cfg(not(feature="slint-about"))] ContrastRole(u8),
 #[cfg(not(feature="slint-about"))] ContrastDetailBack,
 #[cfg(not(feature="slint-about"))] ContrastStep(bool),
 #[cfg(not(feature="slint-about"))] ContrastSummary,
 #[cfg(not(feature="slint-about"))] ContrastSummaryBack,
 #[cfg(not(feature="slint-about"))] ContrastLowest(bool),
 #[cfg(not(feature="slint-about"))] ContrastDelta,
 #[cfg(not(feature="slint-about"))] ContrastDeltaBack,
}
use self::Action::*;

// The four quick-cycle accents remain in their original order. Additional
// native swatches are available through the explicit transactional gallery.
#[cfg(not(feature="slint-about"))]
const ACCENTS:[(&[u8],Rgb);12]=[
 (b"AMBER",(247,159,60)),(b"MINT",(105,215,193)),(b"ROSE",(234,127,183)),(b"SKY",(148,188,253)),
 (b"TEAL",(38,181,184)),(b"LILAC",(180,155,240)),(b"LIME",(153,200,92)),(b"GOLD",(232,192,92)),
 (b"CORAL",(245,131,111)),(b"BLUE",(100,151,255)),(b"SLATE",(146,164,188)),(b"PLUM",(188,125,226)),
];
#[cfg(not(feature="slint-about"))]
pub(super) fn accent_color(index:u8)->Option<Rgb>{ACCENTS.get(usize::from(index)).map(|a|a.1)}
fn accent_name(index:u8)->&'static [u8]{
 #[cfg(not(feature="slint-about"))] {ACCENTS.get(usize::from(index)).unwrap_or(&ACCENTS[0]).0}
 #[cfg(feature="slint-about")] {match index{1=>b"MINT",2=>b"ROSE",3=>b"SKY",_=>b"AMBER"}}
}

#[derive(Clone,Copy,Default,PartialEq,Eq)]
pub(super) struct StyleSpec { accent:u8, wallpaper:u8, crisp:bool, quiet_dock:bool }
impl StyleSpec {
 #[cfg(not(feature="slint-about"))]
 pub(super) fn status_tokens(self)->[&'static [u8];4]{
  [accent_name(self.accent),self.wallpaper_token(),
   if self.crisp{b"CHROME CRISP"}else{b"CHROME STD"},if self.quiet_dock{b"DOCK QUIET"}else{b"DOCK STD"}]
 }
 #[cfg(not(feature="slint-about"))]
 fn wallpaper_token(self)->&'static [u8]{
  match self.wallpaper{1=>b"WALL REVERSE",2=>b"WALL FLAT",3=>b"WALL HORIZON",4=>b"WALL GLOW",_=>b"WALL GRAD"}
 }
 fn wallpaper_name(self)->&'static [u8]{
  match self.wallpaper{1=>b"REVERSE",2=>b"FLAT",#[cfg(not(feature="slint-about"))] 3=>b"HORIZON",
   #[cfg(not(feature="slint-about"))] 4=>b"GLOW",_=>b"GRADIENT"}
 }
 fn cycle_wallpaper(&mut self){
  self.wallpaper=(self.wallpaper+1)%if cfg!(feature="slint-about"){3}else{5};
 }
 /// A symmetric native gradient uses the same two palette stops.
 /// The two central scanlines of an even-height display reach the
 /// exact middle color, and opposite rows always agree.
 pub(super) fn wallpaper_position(self,y:u32,span:u32)->u32{
  #[cfg(not(feature="slint-about"))]
  if matches!(self.wallpaper,3|4){
   let weight=y.min(span-y)*span/(span/2).max(1);
   return if self.wallpaper==4{span-weight}else{weight};
  }
  y
 }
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
  #[cfg(not(feature="slint-about"))] {accent_color(self.accent).unwrap_or(ACCENTS[0].1)}
  #[cfg(feature="slint-about")] {match self.accent{1=>(105,215,193),2=>(234,127,183),3=>(148,188,253),_=>(247,159,60)}}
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
// An applied appearance change is one complete pair, including the theme
// and all four style fields. This is independent of private draft edits
// and saved recipe slots, and remains memory-only for the PID4 session.
#[cfg(not(feature="slint-about"))]
#[derive(Clone,Copy,Default)]
pub(super) struct AppliedHistory { undo:Option<Recipe>, redo:Option<Recipe> }
#[cfg(not(feature="slint-about"))]
impl AppliedHistory{
 pub(super) fn change(&mut self,prior_theme:ShellTheme,prior_style:StyleSpec,theme:ShellTheme,style:StyleSpec){
  let before=Recipe{theme:prior_theme,style:prior_style};
  if before!= (Recipe{theme,style}){self.undo=Some(before);self.redo=None;}
 }
 fn undo(&mut self,current:Recipe)->Option<Recipe>{let previous=self.undo.take()?;self.redo=Some(current);Some(previous)}
 fn redo(&mut self,current:Recipe)->Option<Recipe>{let next=self.redo.take()?;self.undo=Some(current);Some(next)}
}
#[cfg(not(feature="slint-about"))]
impl Recipe {
 fn colors(self)->[Rgb;6]{
  let mut p=self.theme.palette();self.style.palette(&mut p);
  [p.top,p.bottom,p.shell,p.dock,p.button,self.style.accent()]
 }
}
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
 #[cfg(not(feature="slint-about"))] applied_history:AppliedHistory,
 #[cfg(not(feature="slint-about"))] applied_preview:Option<Recipe>,
 #[cfg(not(feature="slint-about"))] accent_candidate:u8,
 #[cfg(not(feature="slint-about"))] style_undo:Option<StyleSpec>,
 #[cfg(not(feature="slint-about"))] style_redo:Option<StyleSpec>,
}
impl Studio{
 pub(super) fn new(theme:ShellTheme,style:StyleSpec)->Self{
  Self{page:Page::Compare,baseline:theme,candidate:turn(theme,false),inspect:false,baseline_on:false,draft:style,recipes:[None;2],slot:0,preview:None,dark:false,selection:0,gallery_preview:false,#[cfg(not(feature="slint-about"))] shelf:RecipeShelf::default(),#[cfg(not(feature="slint-about"))] applied_history:AppliedHistory::default(),#[cfg(not(feature="slint-about"))] applied_preview:None,#[cfg(not(feature="slint-about"))] accent_candidate:style.accent,#[cfg(not(feature="slint-about"))] style_undo:None,#[cfg(not(feature="slint-about"))] style_redo:None}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn restore_shelf(&mut self,shelf:RecipeShelf){self.recipes=shelf.slots;self.shelf=shelf;}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn saved_shelf(self)->RecipeShelf{self.shelf}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn restore_applied_history(&mut self,history:AppliedHistory){self.applied_history=history;}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn saved_applied_history(self)->AppliedHistory{self.applied_history}
 #[cfg(not(feature="slint-about"))]
 pub(super) fn record_direct_theme(&mut self,old:ShellTheme,style:StyleSpec,new:ShellTheme){
  if old==new{return;}
  self.applied_history.change(old,style,new,style);
  // A separate direct application invalidates the prior historical preview.
  // Keep the private Style draft and recipe slots untouched.
  self.applied_preview=None;
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn applied_preview_active(self)->bool{self.applied_preview.is_some()}
 pub(super) fn shown_theme(self,applied:ShellTheme)->ShellTheme{
  #[cfg(not(feature="slint-about"))]
  if self.page==Page::AppliedHistory{return self.applied_preview.map_or(applied,|r|r.theme);}
  #[cfg(not(feature="slint-about"))]
  if matches!(self.page,Page::Contrast|Page::ContrastDetail(_)|Page::ContrastSummaryDetail(_,_)|Page::ContrastSummary|Page::ContrastDelta){return if self.inspect{self.candidate}else if self.baseline_on{self.baseline}else{applied};}
  if self.page==Page::Recipes{self.preview.map_or(applied,|r|r.theme)}
  else if self.page==Page::Gallery&&self.gallery_preview{self.gallery_theme()}
  else if self.page==Page::Compare&&self.inspect{self.candidate}
  else if self.page==Page::Compare&&self.baseline_on{self.baseline}else{applied}
 }
 pub(super) fn shown_style(self,applied:StyleSpec)->StyleSpec{
  #[cfg(not(feature="slint-about"))]
  if self.page==Page::AppliedHistory{return self.applied_preview.map_or(applied,|r|r.style);}
  #[cfg(not(feature="slint-about"))] if matches!(self.page,Page::AccentGallery|Page::AccentDetail){
   return StyleSpec{accent:self.accent_candidate,..self.draft};
  }
  #[cfg(not(feature="slint-about"))] if matches!(self.page,Page::StyleHistory|Page::StyleCompare){return self.draft;}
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
   #[cfg(not(feature="slint-about"))] AppliedHistory=>self.page==Page::Compare,
   #[cfg(not(feature="slint-about"))] AppliedHistoryBack=>self.page==Page::AppliedHistory,
   #[cfg(not(feature="slint-about"))] AppliedUndo=>self.page==Page::AppliedHistory&&self.applied_history.undo.is_some(),
   #[cfg(not(feature="slint-about"))] AppliedRedo=>self.page==Page::AppliedHistory&&self.applied_history.redo.is_some(),
   #[cfg(not(feature="slint-about"))] AppliedPreview=>self.page==Page::AppliedHistory&&(self.applied_history.undo.is_some()||self.applied_history.redo.is_some()),
   #[cfg(not(feature="slint-about"))] AccentGallery=>self.page==Page::Style,
   #[cfg(not(feature="slint-about"))] AccentPick(index)=>self.page==Page::AccentGallery&&usize::from(index)<ACCENTS.len(),
   #[cfg(not(feature="slint-about"))] AccentUse|AccentCancel|AccentInfo=>self.page==Page::AccentGallery,
   #[cfg(not(feature="slint-about"))] AccentInfoBack=>self.page==Page::AccentDetail,
   #[cfg(not(feature="slint-about"))] StyleHistory=>self.page==Page::Style,
   #[cfg(not(feature="slint-about"))] StyleHistoryBack|StyleCompare=>self.page==Page::StyleHistory,
   #[cfg(not(feature="slint-about"))] StyleCompareBack=>self.page==Page::StyleCompare,
   #[cfg(not(feature="slint-about"))] StyleUndo=>self.page==Page::StyleHistory&&self.style_undo.is_some(),
   #[cfg(not(feature="slint-about"))] StyleRedo=>self.page==Page::StyleHistory&&self.style_redo.is_some(),
   #[cfg(not(feature="slint-about"))] ContrastStep(back)=>match self.page{
    Page::ContrastDetail(role)|Page::ContrastSummaryDetail(role,_)=>if back{role>0}else{role<4},
    _=>false,
   },
   _=>true,
  }
 }
 pub(super) fn action(&mut self,action:Action,theme:&mut ShellTheme,applied:&mut StyleSpec){
  if !self.enabled(action){return;}
  #[cfg(not(feature="slint-about"))] let before=self.recipes;
  #[cfg(not(feature="slint-about"))] let before_style=self.draft;
  #[cfg(not(feature="slint-about"))] let before_applied=Recipe{theme:*theme,style:*applied};
  match action{
   #[cfg(not(feature="slint-about"))] AppliedHistory=>{self.applied_preview=None;self.page=Page::AppliedHistory;},
   #[cfg(not(feature="slint-about"))] AppliedHistoryBack=>{self.applied_preview=None;self.page=Page::Compare;},
   #[cfg(not(feature="slint-about"))] AppliedPreview=>{
    // Exactly one of undo/redo is available at a time. The immutable pair
    // is only used by the renderer; applying still needs Undo or Redo.
    self.applied_preview=if self.applied_preview.is_some(){None}else{self.applied_history.undo.or(self.applied_history.redo)};
   },
   #[cfg(not(feature="slint-about"))] AppliedUndo|AppliedRedo=>{
    let target=if action==AppliedUndo{self.applied_history.undo(before_applied)}else{self.applied_history.redo(before_applied)};
    if let Some(target)=target{
     self.applied_preview=None;*theme=target.theme;*applied=target.style;
     self.baseline=*theme;self.candidate=turn(*theme,false);self.draft=*applied;
     self.inspect=false;self.baseline_on=false;self.preview=None;self.gallery_preview=false;
     self.style_undo=None;self.style_redo=None;
    }
   },
   #[cfg(not(feature="slint-about"))] Contrast=>{self.page=Page::Contrast;},
   #[cfg(not(feature="slint-about"))] ContrastBack=>{self.page=Page::Compare;},
   #[cfg(not(feature="slint-about"))] ContrastDelta=>{if self.page==Page::Contrast{self.page=Page::ContrastDelta;}},
   #[cfg(not(feature="slint-about"))] ContrastDeltaBack=>{if self.page==Page::ContrastDelta{self.page=Page::Contrast;}},
   #[cfg(not(feature="slint-about"))] ContrastSummary=>{if self.page==Page::Contrast{self.page=Page::ContrastSummary;}},
   #[cfg(not(feature="slint-about"))] ContrastSummaryBack=>{if self.page==Page::ContrastSummary{self.page=Page::Contrast;}},
   #[cfg(not(feature="slint-about"))] ContrastLowest(next)=>{
    if self.page==Page::ContrastSummary{
     let theme=if next{self.candidate}else{self.baseline};
     let (role,_)=contrast_summary(contrast_pairs(theme,*applied));
     self.page=Page::ContrastSummaryDetail(role as u8,next);
    }
   },
   #[cfg(not(feature="slint-about"))] ContrastRole(role)=>{if self.page==Page::Contrast&&role<5{self.page=Page::ContrastDetail(role);}},
   #[cfg(not(feature="slint-about"))] ContrastStep(back)=>{
    // Enabled checks the endpoint. The summary's original column is
    // retained even when the reader visits a different role.
    let step=|role:u8|if back{role-1}else{role+1};
    match self.page{
     Page::ContrastDetail(role)=>self.page=Page::ContrastDetail(step(role)),
     Page::ContrastSummaryDetail(role,origin)=>self.page=Page::ContrastSummaryDetail(step(role),origin),
     _=>{},
    }
   },
   #[cfg(not(feature="slint-about"))] ContrastDetailBack=>{match self.page{
    Page::ContrastDetail(_)=>self.page=Page::Contrast,
    Page::ContrastSummaryDetail(_,_)=>self.page=Page::ContrastSummary,
    _=>{},
   }},
   #[cfg(not(feature="slint-about"))] RecipeRecovery=>{self.preview=None;self.page=Page::RecipeRecovery;},
   #[cfg(not(feature="slint-about"))] RecoveryBack=>{self.page=Page::Recipes;},
   #[cfg(not(feature="slint-about"))] CompareRecipes=>{if self.page==Page::RecipeRecovery{self.page=Page::RecipeCompare;}},
   #[cfg(not(feature="slint-about"))] CompareRecipesBack=>{if self.page==Page::RecipeCompare{self.page=Page::RecipeRecovery;}},
   #[cfg(not(feature="slint-about"))] RecipeTokens=>{if self.page==Page::RecipeCompare{self.page=Page::RecipeTokens;}},
   #[cfg(not(feature="slint-about"))] RecipeTokensBack=>{if self.page==Page::RecipeTokens{self.page=Page::RecipeCompare;}},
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
   AccentBack=>self.draft.accent=if self.draft.accent<4{(self.draft.accent+3)%4}else{3},
   AccentNext=>self.draft.accent=if self.draft.accent<4{(self.draft.accent+1)%4}else{0},
   #[cfg(not(feature="slint-about"))] AccentGallery=>{self.accent_candidate=self.draft.accent;self.page=Page::AccentGallery;},
   #[cfg(not(feature="slint-about"))] AccentPick(index)=>self.accent_candidate=index,
   #[cfg(not(feature="slint-about"))] AccentUse=>{self.draft.accent=self.accent_candidate;self.page=Page::Style;},
   #[cfg(not(feature="slint-about"))] AccentCancel=>{self.accent_candidate=self.draft.accent;self.page=Page::Style;},
   #[cfg(not(feature="slint-about"))] AccentInfo=>self.page=Page::AccentDetail,
   #[cfg(not(feature="slint-about"))] AccentInfoBack=>self.page=Page::AccentGallery,
   #[cfg(not(feature="slint-about"))] StyleHistory=>self.page=Page::StyleHistory,
   #[cfg(not(feature="slint-about"))] StyleHistoryBack=>self.page=Page::Style,
   #[cfg(not(feature="slint-about"))] StyleCompare=>self.page=Page::StyleCompare,
   #[cfg(not(feature="slint-about"))] StyleCompareBack=>self.page=Page::StyleHistory,
   #[cfg(not(feature="slint-about"))] StyleUndo=>if let Some(previous)=self.style_undo.take(){self.style_redo=Some(self.draft);self.draft=previous;},
   #[cfg(not(feature="slint-about"))] StyleRedo=>if let Some(next)=self.style_redo.take(){self.style_undo=Some(self.draft);self.draft=next;},
   Wallpaper=>self.draft.cycle_wallpaper(),
   Chrome=>self.draft.crisp=!self.draft.crisp,
   Dock=>self.draft.quiet_dock=!self.draft.quiet_dock,
   ResetStyle=>self.draft=StyleSpec::default(),
   ApplyStyle=>{*applied=self.draft;self.page=Page::Compare;},
   CancelStyle=>{self.draft=*applied;self.page=Page::Compare;},
   Open|Back=>(),
  }
  #[cfg(not(feature="slint-about"))]
  if matches!(action,CaptureApplied|CaptureDraft|ClearRecipe|SwapRecipes){self.shelf.change(before,self.recipes);}
  #[cfg(not(feature="slint-about"))]
  if matches!(action,ApplyTheme|ApplyStyle|ApplyRecipe){
   self.applied_history.change(before_applied.theme,before_applied.style,*theme,*applied);
  }
  #[cfg(not(feature="slint-about"))] {
   // This recovery belongs only to the private current Style draft.
   // Opening a new draft or committing/cancelling clears its history.
   if matches!(action,Style|ApplyStyle|CancelStyle|ApplyRecipe){self.style_undo=None;self.style_redo=None;}
   else if matches!(action,AccentBack|AccentNext|AccentUse|Wallpaper|Chrome|Dock|ResetStyle|EditRecipe)&&before_style!=self.draft{
    self.style_undo=Some(before_style);self.style_redo=None;
   }
  }
 }
 pub(super) fn choices(self)->&'static [LauncherChoice]{
  match self.page{Page::Compare=>&COMPARE,#[cfg(not(feature="slint-about"))] Page::AppliedHistory=>&APPLIED_HISTORY,#[cfg(feature="slint-about")] Page::Style=>&STYLE,#[cfg(not(feature="slint-about"))] Page::Style=>&STYLE_NATIVE,#[cfg(not(feature="slint-about"))] Page::AccentGallery=>&ACCENT_GALLERY,#[cfg(not(feature="slint-about"))] Page::AccentDetail=>&ACCENT_DETAIL,#[cfg(not(feature="slint-about"))] Page::StyleHistory=>&STYLE_HISTORY,#[cfg(not(feature="slint-about"))] Page::StyleCompare=>&STYLE_COMPARE,Page::Recipes=>RECIPES,Page::Gallery=>if self.dark{&GALLERY_DARK}else{&GALLERY_LIGHT}, #[cfg(not(feature="slint-about"))] Page::RecipeRecovery=>&RECOVERY, #[cfg(not(feature="slint-about"))] Page::RecipeCompare=>&RECIPE_COMPARE, #[cfg(not(feature="slint-about"))] Page::RecipeTokens=>&RECIPE_TOKENS, #[cfg(not(feature="slint-about"))] Page::Contrast=>&CONTRAST, #[cfg(not(feature="slint-about"))] Page::ContrastDetail(_)|Page::ContrastSummaryDetail(_,_)=>&CONTRAST_DETAIL, #[cfg(not(feature="slint-about"))] Page::ContrastSummary=>&CONTRAST_SUMMARY, #[cfg(not(feature="slint-about"))] Page::ContrastDelta=>&CONTRAST_DELTA}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn choices_for_access(self,large:bool)->&'static [LauncherChoice]{
  if large{match self.page{
   Page::Compare=>&COMPARE_LARGE,Page::RecipeCompare=>&RECIPE_COMPARE_LARGE,Page::RecipeTokens=>&RECIPE_TOKENS_LARGE,Page::Style=>&STYLE_LARGE,Page::Recipes=>&RECIPES_LARGE,Page::Gallery=>if self.dark{&GALLERY_DARK_LARGE}else{&GALLERY_LIGHT_LARGE},Page::AccentGallery=>&ACCENT_GALLERY_LARGE,Page::StyleHistory=>&STYLE_HISTORY_LARGE,
   Page::AppliedHistory=>&APPLIED_HISTORY_LARGE,Page::Contrast=>&CONTRAST_LARGE,
   Page::StyleCompare=>&STYLE_COMPARE_LARGE,_=>self.choices(),
  }}else{self.choices()}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_applied_history(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32,theme:ShellTheme,style:StyleSpec,focus:Option<Action>,large:bool){
  let (title,target)=if focus==Some(AppliedRedo){(b"REDO TO".as_slice(),self.applied_history.redo)}
   else if focus==Some(AppliedUndo)||self.applied_history.undo.is_some(){(b"UNDO TO".as_slice(),self.applied_history.undo)}
   else{(b"REDO TO".as_slice(),self.applied_history.redo)};
  Self::render_recipe_columns(row,h,ink,rgb,[(b"APPLIED",Some(Recipe{theme,style})),(title,target)],large);
  if !large{row.text(42,h-57,if self.applied_preview.is_some(){b"PREVIEW ONLY NO APPLY"}else{b"ENTER APPLIES UNDO/REDO"},ink);}
 }
 #[cfg(not(feature="slint-about"))]
 fn render_recipe_columns(row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32,columns:[(&[u8],Option<Recipe>);2],large:bool){
  use super::dock_quick::fitted_label;
  for (x,(heading,value)) in [42,205].into_iter().zip(columns){
   let (title_y,theme_y,accent_y,wall_y,chrome_y,dock_y)=if large{(249,226,203,180,157,134)}else{(249,231,211,190,170,150)};
   fitted_label(row,x,h-title_y,145,heading,large,ink);
   let Some(r)=value else{fitted_label(row,x,h-theme_y,145,b"NONE",large,ink);continue;};
   fitted_label(row,x,h-theme_y,145,theme_name(r.theme),large,ink);
   row.fill(x,h-accent_y,16,if large{21}else{14},rgb(r.style.accent()));
   fitted_label(row,x+23,h-accent_y,120,accent_name(r.style.accent),large,ink);
   fitted_label(row,x,h-wall_y,145,r.style.wallpaper_token(),large,ink);
   fitted_label(row,x,h-chrome_y,145,if r.style.crisp{b"CHROME CRISP"}else{b"CHROME STD"},large,ink);
   fitted_label(row,x,h-dock_y,145,if r.style.quiet_dock{b"DOCK QUIET"}else{b"DOCK STD"},large,ink);
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_large_recipe_compare(self,row:&mut SceneRow<'_>,h:i32,ink:u32,theme:ShellTheme,style:StyleSpec,rgb:impl Fn(Rgb)->u32){
  Self::render_recipe_columns(row,h,ink,rgb,[(b"SLOT A",self.recipes[0]),(b"SLOT B",self.recipes[1])],true);
  let applied=Recipe{theme,style};
  for (x,recipe) in [42,205].into_iter().zip(self.recipes){
   if let Some(recipe)=recipe{
    super::dock_quick::fitted_label(row,x,h-111,145,if recipe==applied{b"APPLIED"}else{b"DIFFERS"},true,ink);
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_large_recipe_recovery(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
  use super::dock_quick::fitted_label;
  for (x,label,slots) in [(42,b"UNDO SLOTS".as_slice(),self.shelf.undo),(205,b"REDO SLOTS".as_slice(),self.shelf.redo)]{
   fitted_label(row,x,h-249,145,label,true,ink);
   if let Some(slots)=slots{
    for (slot,off) in [(0,226),(1,203)]{
     fitted_label(row,x,h-off,18,if slot==0{b"A"}else{b"B"},true,ink);
     fitted_label(row,x+24,h-off,121,slots[slot].map_or(b"EMPTY".as_slice(),|r|theme_name(r.theme)),true,ink);
    }
   }else{fitted_label(row,x,h-226,145,b"NONE",true,ink);}
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_accent_gallery(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32,large:bool){
  use super::dock_quick::fitted_label;
  let title=if large{254}else{249};
  fitted_label(row,42,h-title,145,b"DRAFT",large,ink);fitted_label(row,205,h-title,145,b"PREVIEW",large,ink);
  for (x,index) in [(42,self.draft.accent),(205,self.accent_candidate)]{
   if let Some(color)=accent_color(index){row.fill(x,h-231,16,if large{18}else{14},rgb(color));}
   fitted_label(row,x+23,h-231,120,accent_name(index),large,ink);
  }
  // The normal footer is too short for 21-pixel text. Its clear controls
  // remain present in Large Labels mode instead of drawing over them.
  if !large{row.text(42,h-57,b"STYLE PREVIEW ONLY",ink);}
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_style_history(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32,focus:Option<Action>,large:bool){
  let (title,other)=if focus==Some(StyleRedo){(b"REDO TO".as_slice(),self.style_redo)}
   else if focus==Some(StyleUndo)||self.style_undo.is_some(){(b"UNDO TO".as_slice(),self.style_undo)}
   else{(b"REDO TO".as_slice(),self.style_redo)};
  Self::render_style_pair(row,h,ink,rgb,[(if large{b"DRAFT".as_slice()}else{b"CURRENT".as_slice()},Some(self.draft)),(title,other)],large);
  if !large{row.text(42,h-57,b"DRAFT ONLY NO APPLY",ink);}
 }
 #[cfg(not(feature="slint-about"))]
 fn render_style_pair(row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32,columns:[(&[u8],Option<StyleSpec>);2],large:bool){
  use super::dock_quick::fitted_label;
  for (x,(heading,style)) in [42,205].into_iter().zip(columns){
   let (heading_y,accent_y,wall_y,chrome_y,dock_y)=if large{(249,224,199,174,149)}else{(249,231,207,184,161)};
   fitted_label(row,x,h-heading_y,145,heading,large,ink);
   let Some(style)=style else {fitted_label(row,x,h-accent_y,145,b"NONE",large,ink);continue;};
   row.fill(x,h-accent_y,16,if large{21}else{14},rgb(style.accent()));
   let names=style.status_tokens();
   fitted_label(row,x+23,h-accent_y,120,names[0],large,ink);
   fitted_label(row,x,h-wall_y,145,names[1],large,ink);
   fitted_label(row,x,h-chrome_y,145,names[2],large,ink);
   fitted_label(row,x,h-dock_y,145,names[3],large,ink);
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn style_difference_count(self,applied:StyleSpec)->u8{
  u8::from(self.draft.accent!=applied.accent)+u8::from(self.draft.wallpaper!=applied.wallpaper)
   +u8::from(self.draft.crisp!=applied.crisp)+u8::from(self.draft.quiet_dock!=applied.quiet_dock)
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_style_compare(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32,applied:StyleSpec,large:bool){
  Self::render_style_pair(row,h,ink,rgb,[(b"APPLIED",Some(applied)),(b"DRAFT",Some(self.draft))],large);
  let summary=[b'0'+self.style_difference_count(applied),b' ',b'C',b'H',b'A',b'N',b'G',b'E',b'D'];
  super::dock_quick::fitted_label(row,42,h-if large{118}else{126},285,&summary,large,ink);
  if !large{row.text(42,h-57,b"NO STYLE APPLIED",ink);}
 }
 /// Read-only view of the candidate color and the actual keyboard focus
 /// cue. Cool Focus takes precedence over High Contrast, as in the renderer.
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_accent_detail(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32,high:bool,cool:bool,large:bool){
  use super::dock_quick::fitted_label;
  let selected=accent_color(self.accent_candidate).unwrap_or(ACCENTS[0].1);
  let (effective,reason)=if cool{((105,216,255),b"COOL FOCUS OVERRIDE".as_slice())}
   else if high{((247,159,60),b"HIGH CONTRAST OVERRIDE".as_slice())}
   else{(selected,b"DRAFT TOKEN ACTIVE".as_slice())};
  let title=if large{254}else{249};
  fitted_label(row,42,h-title,306,b"CANDIDATE ACCENT",large,ink);
  fitted_label(row,42,h-231,120,accent_name(self.accent_candidate),large,ink);
  fitted_label(row,165,h-231,132,&color_hex(selected),large,ink);
  row.fill(306,h-231,18,if large{18}else{14},rgb(selected));
  for (x,label,value) in [(42,b"R".as_slice(),selected.0),(140,b"G",selected.1),(238,b"B",selected.2)]{
   fitted_label(row,x,h-204,24,label,large,ink);
   let (digits,n)=super::desktop_capacity::decimal(u64::from(value));fitted_label(row,x+24,h-204,72,&digits[..n],large,ink);
  }
  fitted_label(row,42,h-175,120,b"FOCUS HEX",large,ink);fitted_label(row,165,h-175,132,&color_hex(effective),large,ink);
  row.fill(306,h-175,18,if large{18}else{14},rgb(effective));
  fitted_label(row,42,h-150,306,reason,large,ink);
  fitted_label(row,42,h-120,306,b"READ ONLY",large,ink);
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_contrast(self,row:&mut SceneRow<'_>,h:i32,ink:u32,style:StyleSpec,rgb:impl Fn(Rgb)->u32,large:bool){
  use super::dock_quick::fitted_label;
  if let Page::ContrastDetail(role)|Page::ContrastSummaryDetail(role,_)=self.page{self.render_contrast_detail(row,h,ink,style,role,rgb,large);return;}
  let (base,candidate)=(contrast_pairs(self.baseline,style),contrast_pairs(self.candidate,style));
  if self.page==Page::ContrastDelta{
   fitted_label(row,42,h-249,306,b"NEXT MINUS BASE",large,ink);
   for (x,width,label) in [(42,120,b"ROLE".as_slice()),(168,96,b"DELTA"),(266,82,b"PASS")]{fitted_label(row,x,h-226,width,label,large,ink);}
   for (i,((before,after),role)) in base.into_iter().zip(candidate).zip(CONTRAST_ROLES).enumerate(){
    let y=h-203+23*i as i32;
    fitted_label(row,42,y,120,role,large,ink);
    fitted_label(row,168,y,96,&delta_label(before.0,after.0),large,ink);
    fitted_label(row,266,y,82,pass_change(before.1,after.1),large,ink);
   }
   fitted_label(row,42,h-90,306,b"TOKEN RATIOS ONLY",large,ink);
   return;
  }
  if self.page==Page::ContrastSummary{
   // Summarize only the five existing opaque token-pair measurements.
   // A tie uses the first displayed role; no accessibility certification.
   for (x,heading,theme,pairs) in [(42,b"BASE".as_slice(),self.baseline,base),(205,b"NEXT".as_slice(),self.candidate,candidate)]{
    let (weakest,passing)=contrast_summary(pairs);
    let pass=[b'0'+passing,b'/',b'5'];
    for (off,label) in [(249,heading),(226,theme_name(theme)),(203,b"PASS COUNT"),(180,&pass),
      (157,b"LOWEST ROLE"),(134,CONTRAST_ROLES[weakest])]{fitted_label(row,x,h-off,145,label,large,ink);}
    fitted_label(row,x,h-111,145,&ratio_label(pairs[weakest]),large,ink);
   }
   fitted_label(row,42,h-90,306,b"TOKENS ONLY MIN 4.50",large,ink);
   return;
  }
  if large{
   for (x,span,offset,label) in [(42,120,249,b"TOKENS".as_slice()),(42,120,226,b"MIN 4.50"),
     (166,90,249,b"BASE"),(264,90,249,b"NEXT"),
     (166,90,226,theme_name(self.baseline)),(264,90,226,theme_name(self.candidate))]{
    fitted_label(row,x,h-offset,span,label,true,ink);
   }
   for index in 0..5{
    let y=h-203+24*index as i32;
    fitted_label(row,166,y,90,&ratio_label(base[index]),true,ink);
    fitted_label(row,264,y,90,&ratio_label(candidate[index]),true,ink);
   }
   return;
  }
  row.text(42,h-249,b"TOKEN PAIRS ONLY",ink);
  row.text(42,h-230,b"ROLE",ink);
  row.text(180,h-230,b"BASE",ink);
  row.text(266,h-230,b"NEXT",ink);
  row.text(180,h-213,theme_name(self.baseline),ink);
  row.text(266,h-213,theme_name(self.candidate),ink);
  for index in 0..5{
   let y=h-194+18*index as i32;
   row.text(180,y,&ratio_label(base[index]),ink);
   row.text(266,y,&ratio_label(candidate[index]),ink);
  }
  row.text(42,h-96,b"4.50 MIN P PASS F FAIL",ink);
 }
 #[cfg(not(feature="slint-about"))]
 fn render_contrast_detail(self,row:&mut SceneRow<'_>,h:i32,ink:u32,style:StyleSpec,role:u8,rgb:impl Fn(Rgb)->u32,large:bool){
  use super::dock_quick::fitted_label;
  let Some(name)=CONTRAST_ROLES.get(usize::from(role))else{return;};
  if large{
   fitted_label(row,42,h-254,70,b"ROLE",true,ink);
   fitted_label(row,125,h-254,220,name,true,ink);
  }else{row.text(42,h-249,b"ROLE",ink);row.text(114,h-249,name,ink);}
  let (theme_y,sample_y,ink_y,fill_y,ratio_y)=if large{(229,204,164,141,118)}else{(230,209,164,145,126)};
  for (x,theme) in [(42,self.baseline),(205,self.candidate)]{
   let Some((fg,bg))=contrast_colors(theme,style,role)else{return;};
   fitted_label(row,x,h-theme_y,145,theme_name(theme),large,ink);
   row.fill(x,h-sample_y,130,36,ink);row.fill(x+1,h-sample_y+1,128,34,rgb(bg));
   fitted_label(row,x+12,h-sample_y+if large{7}else{11},106,b"SAMPLE",large,rgb(fg));
   let mut value=*b"INK 000000";value[4..].copy_from_slice(&color_hex(fg));fitted_label(row,x,h-ink_y,145,&value,large,ink);
   let mut value=*b"FILL 000000";value[5..].copy_from_slice(&color_hex(bg));fitted_label(row,x,h-fill_y,145,&value,large,ink);
   fitted_label(row,x,h-ratio_y,145,&ratio_label(contrast_pairs(theme,style)[usize::from(role)]),large,ink);
  }
  if large{
   fitted_label(row,42,h-94,306,b"TOKEN 4.50 P PASS F FAIL",true,ink);
  }else{
   row.text(42,h-104,b"HEX TOKENS ONLY",ink);
   row.text(42,h-86,b"4.50 MIN P PASS F FAIL",ink);
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_recipe_compare(self,row:&mut SceneRow<'_>,h:i32,ink:u32,theme:ShellTheme,style:StyleSpec,rgb:impl Fn(Rgb)->u32){
  let applied=Recipe{theme,style};
  for (x,slot,title) in [(42,0,b"SLOT A".as_slice()),(205,1,b"SLOT B".as_slice())]{
   row.text(x,h-249,title,ink);
   let Some(r)=self.recipes[slot]else{row.text(x,h-229,b"EMPTY",ink);continue;};
   row.text(x,h-229,b"THEME",ink);row.text(x+68,h-229,theme_name(r.theme),ink);
   let accent=accent_name(r.style.accent);
   row.text(x,h-209,b"ACC",ink);row.text(x+48,h-209,accent,ink);
   row.fill(x+116,h-209,20,14,ink);row.fill(x+117,h-208,18,12,rgb(r.style.accent()));
   row.text(x,h-189,r.style.wallpaper_token(),ink);
   row.text(x,h-169,if r.style.crisp{b"CHROME CRISP"}else{b"CHROME STD"},ink);
   row.text(x,h-149,if r.style.quiet_dock{b"DOCK QUIET"}else{b"DOCK STD"},ink);
   for (i,color) in r.colors().into_iter().take(5).enumerate(){
    let sx=x+i as i32*26;row.fill(sx,h-129,22,14,ink);row.fill(sx+1,h-128,20,12,rgb(color));
   }
   row.text(x,h-108,if r==applied{b"APPLIED"}else{b"DIFFERS"},ink);
  }
  row.text(42,h-57,b"NO THEME CHANGES",ink);
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_recipe_tokens(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
  row.text(42,h-249,b"RGB HEX",ink);
  row.text(162,h-249,b"SLOT A",ink);row.text(264,h-249,b"SLOT B",ink);
  let slots=self.recipes.map(|recipe|recipe.map(Recipe::colors));
  for (i,label) in [b"TOP".as_slice(),b"BOTTOM",b"SHELL",b"DOCK",b"BUTTON",b"ACCENT"].into_iter().enumerate(){
   let y=h-220+20*i as i32;row.text(42,y,label,ink);
   for (slot,x) in [(0,162),(1,264)]{
    if let Some(colors)=slots[slot]{row.text(x,y,&color_hex(colors[i]),ink);}
    else{row.text(x,y,b"NONE",ink);}
   }
  }
  row.text(42,h-57,b"READ ONLY",ink);
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_large_recipe_tokens(self,row:&mut SceneRow<'_>,h:i32,ink:u32){
  use super::dock_quick::fitted_label;
  for (x,span,label) in [(42,112,b"RGB HEX".as_slice()),(162,90,b"SLOT A"),(264,90,b"SLOT B")]{
   fitted_label(row,x,h-254,span,label,true,ink);
  }
  let slots=self.recipes.map(|recipe|recipe.map(Recipe::colors));
  for (i,label) in [b"TOP".as_slice(),b"BOTTOM",b"SHELL",b"DOCK",b"BUTTON",b"ACCENT"].into_iter().enumerate(){
   let y=h-230+24*i as i32;
   fitted_label(row,42,y,112,label,true,ink);
   for (slot,x) in [(0,162),(1,264)]{
    if let Some(colors)=slots[slot]{fitted_label(row,x,y,90,&color_hex(colors[i]),true,ink);}
    else{fitted_label(row,x,y,90,b"NONE",true,ink);}
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_large_compare(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32){
  use super::dock_quick::fitted_label;
  for (x,theme,heading) in [(42,self.baseline,b"BASELINE".as_slice()),(205,self.candidate,b"CANDIDATE".as_slice())]{
   fitted_label(row,x,h-254,145,heading,true,ink);
   fitted_label(row,x,h-231,100,theme_name(theme),true,ink);
   let p=theme.palette();
   for (i,c) in [p.top,p.shell,p.button].into_iter().enumerate(){
    let sx=x+100+i as i32*15;
    row.fill(sx,h-229,13,18,ink);row.fill(sx+1,h-228,11,16,rgb(c));
   }
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_large_recipes(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32){
  use super::dock_quick::fitted_label;
  for (x,slot,title) in [(42,0,b"SLOT A".as_slice()),(205,1,b"SLOT B".as_slice())]{
   fitted_label(row,x,h-254,145,title,true,ink);
   let recipe=self.recipes[slot];
   fitted_label(row,x,h-231,100,recipe.map_or(b"EMPTY".as_slice(),|r|theme_name(r.theme)),true,ink);
   if let Some(r)=recipe{row.fill(x+109,h-229,18,18,rgb(r.style.accent()));}
  }
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_large_gallery(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32){
  use super::dock_quick::fitted_label;
  let theme=self.gallery_theme();let p=theme.palette();
  fitted_label(row,42,h-254,306,if self.dark{b"DARK FAMILY"}else{b"LIGHT FAMILY"},true,ink);
  fitted_label(row,42,h-231,105,theme_name(theme),true,ink);
  for (i,color) in [p.top,p.bottom,p.shell,p.button,p.ink].into_iter().enumerate(){
   let x=153+i as i32*39;
   row.fill(x,h-229,31,18,ink);row.fill(x+1,h-228,29,16,rgb(color));
  }
  fitted_label(row,42,h-82,306,if self.gallery_preview{b"GALLERY PREVIEW"}else{b"APPLIED THEME SHOWN"},true,ink);
 }
 #[cfg(not(feature="slint-about"))]
 pub(super) fn render_large_style(self,row:&mut SceneRow<'_>,h:i32,ink:u32,rgb:impl Fn(Rgb)->u32){
  use super::dock_quick::fitted_label;
  fitted_label(row,42,h-254,145,b"FOCUS ACCENT",true,ink);
  fitted_label(row,205,h-254,145,b"WALLPAPER",true,ink);
  row.fill(42,h-229,16,18,rgb(self.draft.accent()));
  fitted_label(row,65,h-231,120,accent_name(self.draft.accent),true,ink);
  fitted_label(row,205,h-231,100,self.draft.wallpaper_name(),true,ink);
  fitted_label(row,310,h-231,42,&[b'1'+self.draft.wallpaper,b'/',b'5'],true,ink);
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
   #[cfg(not(feature="slint-about"))]
   let status:&[u8]=if self.inspect{b"CANDIDATE LIVE"}else if self.baseline_on{b"BASELINE LIVE"}else{b"APPLIED SHOWN"};
   #[cfg(feature="slint-about")]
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
   #[cfg(not(feature="slint-about"))] if self.page==Page::AccentGallery{
    self.render_accent_gallery(row,h,ink,rgb,false);return;
   }
   let name=accent_name(self.draft.accent);
   row.text(42,h-249,b"FOCUS ACCENT",ink);
   row.fill(42,h-231,16,14,rgb(self.draft.accent()));
   row.text(65,h-231,name,ink);
   row.text(205,h-249,b"WALLPAPER",ink);
   let wall:&[u8]=self.draft.wallpaper_name();
   row.text(205,h-231,wall,ink);
   #[cfg(not(feature="slint-about"))]
   row.text(310,h-231,&[b'1'+self.draft.wallpaper,b'/',b'5'],ink);
   row.text(42,h-57,b"LIVE PREVIEW ONLY",ink);
  }
 }
 pub(super) fn selected(self,action:Action)->bool{
  match action{#[cfg(not(feature="slint-about"))] AppliedPreview=>self.applied_preview.is_some(),#[cfg(not(feature="slint-about"))] AccentPick(i)=>self.accent_candidate==i,Slot(i)=>self.slot==i,GalleryTheme(i)=>self.selection==i,PreviewGallery=>self.gallery_preview,PreviewRecipe=>self.preview.is_some(),Inspect=>self.inspect,ShowBaseline=>self.baseline_on,Chrome=>self.draft.crisp,Dock=>self.draft.quiet_dock,_=>false}
 }
}

const fn c(x:i16,y:i16,a:Action,label:&'static [u8],selected:&'static [u8])->LauncherChoice{
 ((x,y,153,24),LauncherAction::Studio(a),label,selected)
}
const COMPARE:[LauncherChoice;if cfg!(feature="slint-about"){10}else{12}]=[
 c(32,195,Previous,b"PREVIOUS",b""),c(195,195,Next,b"NEXT",b""),
 c(32,168,Inspect,b"PREVIEW",b"PREVIEW ON"),c(195,168,Pin,b"PIN BASE",b""),
 c(32,141,Swap,b"SWAP",b""),c(195,141,ApplyTheme,b"APPLY THEME",b""),
 #[cfg(not(feature="slint-about"))]
 ((230,61,118,18),LauncherAction::Studio(AppliedHistory),b"RECOVERY",b""),
 c(32,114,ResetTheme,b"RESET PAIR",b""),c(195,114,Style,b"STYLE",b""),
 c(32,87,Back,b"BACK",b""),c(195,87,ShowBaseline,b"BASE LIVE",b"BASE ON"),
 #[cfg(not(feature="slint-about"))]
 ((118,220,82,22),LauncherAction::Studio(Contrast),b"RATIO",b""),
];
#[cfg(not(feature="slint-about"))]
const COMPARE_LARGE:[LauncherChoice;12]={
 let mut result=COMPARE;
 let geometry=[(32,181),(195,181),(32,155),(195,155),(32,129),(195,129),
  (195,207),(32,103),(195,103),(32,77),(195,77),(32,207)];
 let mut i=0;
 while i<result.len(){
  result[i].0=(geometry[i].0,geometry[i].1,153,24);i+=1;
 }
 result
};
#[cfg(not(feature="slint-about"))]
pub(super) const CONTRAST_INDEX:usize=11;
#[cfg(not(feature="slint-about"))]
pub(super) const APPLIED_HISTORY_INDEX:usize=6;
#[cfg(not(feature="slint-about"))]
const APPLIED_HISTORY:[LauncherChoice;4]=[
 c(32,119,AppliedUndo,b"UNDO APPLY",b""),c(195,119,AppliedRedo,b"REDO APPLY",b""),
 c(32,87,AppliedHistoryBack,b"BACK THEME",b""),c(195,87,AppliedPreview,b"PREVIEW",b"STOP PREVIEW"),
];
#[cfg(not(feature="slint-about"))]
const APPLIED_HISTORY_LARGE:[LauncherChoice;4]=[
 c(32,110,AppliedUndo,b"UNDO APPLY",b""),c(195,110,AppliedRedo,b"REDO APPLY",b""),
 c(32,82,AppliedHistoryBack,b"BACK THEME",b""),c(195,82,AppliedPreview,b"PREVIEW",b"STOP PREVIEW"),
];
#[cfg(not(feature="slint-about"))]
const CONTRAST_ROLES:[&[u8];5]=[b"SHELL",b"DOCK",b"ACTIVE",b"INACTIVE",b"ACTION"];
#[cfg(not(feature="slint-about"))]
const fn contrast_cell(role:u8)->LauncherChoice{
 ((32,195-18*role as i16,126,18),LauncherAction::Studio(ContrastRole(role)),CONTRAST_ROLES[role as usize],b"")
}
#[cfg(not(feature="slint-about"))]
const CONTRAST:[LauncherChoice;8]=[
 contrast_cell(0),contrast_cell(1),contrast_cell(2),contrast_cell(3),contrast_cell(4),
 ((140,69,100,24),LauncherAction::Studio(ContrastDelta),b"CHANGE",b""),
 ((248,69,100,24),LauncherAction::Studio(ContrastSummary),b"SUMMARY",b""),
 ((32,69,100,24),LauncherAction::Studio(ContrastBack),b"BACK",b""),
];
#[cfg(not(feature="slint-about"))]
const CONTRAST_DELTA:[LauncherChoice;1]=[c(32,69,ContrastDeltaBack,b"BACK",b"")];
#[cfg(not(feature="slint-about"))]
const CONTRAST_DETAIL:[LauncherChoice;3]=[
 ((32,69,90,24),LauncherAction::Studio(ContrastDetailBack),b"BACK",b""),
 ((126,69,110,24),LauncherAction::Studio(ContrastStep(true)),b"PREVIOUS",b""),
 ((240,69,108,24),LauncherAction::Studio(ContrastStep(false)),b"NEXT",b""),
];
#[cfg(not(feature="slint-about"))]
const CONTRAST_SUMMARY:[LauncherChoice;3]=[
 ((32,69,90,24),LauncherAction::Studio(ContrastSummaryBack),b"BACK",b""),
 ((126,69,110,24),LauncherAction::Studio(ContrastLowest(false)),b"BASE LOW",b""),
 ((240,69,108,24),LauncherAction::Studio(ContrastLowest(true)),b"NEXT LOW",b""),
];
#[cfg(not(feature="slint-about"))]
const CONTRAST_LARGE:[LauncherChoice;8]={
 let mut choices=CONTRAST;let mut role=0;
 while role<5{
  choices[role].0=(32,204-24*role as i16,126,24);
  role+=1;
 }
 choices
};
#[cfg(not(feature="slint-about"))]
fn contrast_colors(theme:ShellTheme,style:StyleSpec,role:u8)->Option<(Rgb,Rgb)>{
 let mut palette=theme.palette();style.palette(&mut palette);
 Some(match role{
  0=>(palette.ink,palette.shell),1=>(palette.ink,palette.dock),
  2=>(palette.ink,palette.title),3=>(palette.ink,palette.unfocused),
  4=>(palette.action_ink,palette.button),_=>return None,
 })
}
#[cfg(not(feature="slint-about"))]
fn color_hex((r,g,b):Rgb)->[u8;6]{
 let digits=b"0123456789ABCDEF";
 let nibble=|v:u32|digits[(v&15)as usize];
 [nibble(r>>4),nibble(r),nibble(g>>4),nibble(g),nibble(b>>4),nibble(b)]
}
#[cfg(not(feature="slint-about"))]
fn contrast_pairs(theme:ShellTheme,style:StyleSpec)->[(u16,bool);5]{
 let index=THEMES.iter().position(|&t|t==theme).unwrap_or(0);
 let mut pairs=super::theme_tokens::SHELL_CONTRAST[index];
 // These are the identical role substitutions used by StyleSpec::palette.
 // Wallpaper/accent do not change these opaque foreground/background pairs.
 if style.quiet_dock{pairs[1]=pairs[0];}
 if style.crisp{pairs[3]=pairs[2];}
 pairs
}
#[cfg(not(feature="slint-about"))]
fn contrast_summary(pairs:[(u16,bool);5])->(usize,u8){
 let mut weakest=0;
 let mut passing=0;
 for (role,(ratio,pass)) in pairs.into_iter().enumerate(){
  if ratio<pairs[weakest].0{weakest=role;}
  passing+=u8::from(pass);
 }
 (weakest,passing)
}
#[cfg(not(feature="slint-about"))]
fn delta_label(before:u16,after:u16)->[u8;8]{
 let sign=if after>before{*b"UP "}else if after<before{*b"DN "}else{*b"EQ "};
 let ratio=ratio_label((before.abs_diff(after),true));
 [sign[0],sign[1],sign[2],ratio[0],ratio[1],ratio[2],ratio[3],ratio[4]]
}
#[cfg(not(feature="slint-about"))]
fn pass_change(before:bool,after:bool)->&'static [u8]{
 match (before,after){(false,true)=>b"GAIN",(true,false)=>b"LOSS",_=>b"SAME"}
}
#[cfg(not(feature="slint-about"))]
fn ratio_label((value,pass):(u16,bool))->[u8;6]{
 let digit=|n:u16|b'0'+(n%10) as u8;
 [digit(value/1000),digit(value/100),b'.',digit(value/10),digit(value),if pass{b'P'}else{b'F'}]
}
const STYLE:[LauncherChoice;10]=[
 c(32,195,AccentBack,b"PREV ACCENT",b""),c(195,195,AccentNext,b"NEXT ACCENT",b""),
 c(32,168,Wallpaper,b"WALLPAPER",b""),c(195,168,Chrome,b"CHROME",b"CRISP ON"),
 c(32,87,Recipes,b"RECIPES",b""),c(195,87,Gallery,b"THEME BROWSE",b""),
 c(32,141,Dock,b"QUIET DOCK",b"QUIET ON"),c(195,141,ResetStyle,b"RESET STYLE",b""),
 c(32,114,CancelStyle,b"CANCEL",b""),c(195,114,ApplyStyle,b"APPLY STYLE",b""),
];

#[cfg(not(feature="slint-about"))]
pub(super) const ACCENT_GALLERY_INDEX:usize=2;
#[cfg(not(feature="slint-about"))]
const STYLE_NATIVE:[LauncherChoice;12]=[
 STYLE[0],STYLE[1],((32,215,153,18),LauncherAction::Studio(AccentGallery),b"ACCENTS",b""),
 ((195,215,153,18),LauncherAction::Studio(StyleHistory),b"STYLE EDITS",b""),
 STYLE[2],STYLE[3],STYLE[4],STYLE[5],STYLE[6],STYLE[7],STYLE[8],STYLE[9],
];
// Six non-overlapping full-height rows retain the native action order,
// and leave the live draft tokens above the first hit target.
#[cfg(not(feature="slint-about"))]
const fn large_style_choice(slot:usize,bottom:i16)->LauncherChoice{
 let ((x,_,w,_),action,label,on)=STYLE_NATIVE[slot];
 ((x,bottom,w,24),action,label,on)
}
#[cfg(not(feature="slint-about"))]
const STYLE_LARGE:[LauncherChoice;12]=[
 large_style_choice(0,179),large_style_choice(1,179),
 large_style_choice(2,205),large_style_choice(3,205),
 large_style_choice(4,153),large_style_choice(5,153),
 large_style_choice(6,75),large_style_choice(7,75),
 large_style_choice(8,127),large_style_choice(9,127),
 large_style_choice(10,101),large_style_choice(11,101),
];
#[cfg(not(feature="slint-about"))]
pub(super) const STYLE_HISTORY_INDEX:usize=3;
#[cfg(not(feature="slint-about"))]
pub(super) const STYLE_COMPARE_INDEX:usize=3;
#[cfg(not(feature="slint-about"))]
const STYLE_HISTORY:[LauncherChoice;4]=[
 c(32,119,StyleUndo,b"UNDO EDIT",b""),c(195,119,StyleRedo,b"REDO EDIT",b""),
 c(32,87,StyleHistoryBack,b"BACK STYLE",b""),c(195,87,StyleCompare,b"COMPARE",b""),
];
#[cfg(not(feature="slint-about"))]
const STYLE_COMPARE:[LauncherChoice;1]=[
 c(32,87,StyleCompareBack,b"BACK EDITS",b""),
];
#[cfg(not(feature="slint-about"))]
const STYLE_HISTORY_LARGE:[LauncherChoice;4]=[
 ((32,123,153,24),LauncherAction::Studio(StyleUndo),b"UNDO EDIT",b""),
 ((195,123,153,24),LauncherAction::Studio(StyleRedo),b"REDO EDIT",b""),
 ((32,91,153,24),LauncherAction::Studio(StyleHistoryBack),b"BACK STYLE",b""),
 ((195,91,153,24),LauncherAction::Studio(StyleCompare),b"COMPARE",b""),
];
#[cfg(not(feature="slint-about"))]
const STYLE_COMPARE_LARGE:[LauncherChoice;1]=[
 ((32,91,153,24),LauncherAction::Studio(StyleCompareBack),b"BACK EDITS",b""),
];
#[cfg(not(feature="slint-about"))]
const fn accent_pick(x:i16,y:i16,index:u8)->LauncherChoice{
 ((x,y,100,24),LauncherAction::Studio(AccentPick(index)),ACCENTS[index as usize].0,ACCENTS[index as usize].0)
}
#[cfg(not(feature="slint-about"))]
pub(super) const ACCENT_INFO_INDEX:usize=12;
#[cfg(not(feature="slint-about"))]
const ACCENT_GALLERY:[LauncherChoice;15]=[
 accent_pick(32,211,0),accent_pick(141,211,1),accent_pick(250,211,2),
 accent_pick(32,183,3),accent_pick(141,183,4),accent_pick(250,183,5),
 accent_pick(32,155,6),accent_pick(141,155,7),accent_pick(250,155,8),
 accent_pick(32,127,9),accent_pick(141,127,10),accent_pick(250,127,11),
 ((141,87,100,24),LauncherAction::Studio(AccentInfo),b"INFO",b""),
 ((32,87,100,24),LauncherAction::Studio(AccentCancel),b"CANCEL",b""),
 ((250,87,100,24),LauncherAction::Studio(AccentUse),b"USE",b""),
];
#[cfg(not(feature="slint-about"))]
const ACCENT_GALLERY_LARGE:[LauncherChoice;15]={
 let mut choices=ACCENT_GALLERY;let mut index=0;
 while index<12{
  let (x,b,w,r)=choices[index].0;
  choices[index].0=(x,match b{211=>205,183=>179,155=>153,_=>b},w,r);
  index+=1;
 }
 choices
};
#[cfg(not(feature="slint-about"))]
const ACCENT_DETAIL:[LauncherChoice;1]=[
 c(32,87,AccentInfoBack,b"BACK",b""),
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
const RECIPES_LARGE:[LauncherChoice;12]={
 let mut result=[RECIPES[0];12];let mut i=0;
 let offsets=[179,179,153,153,127,127,101,101,75,75,205,205];
 while i<12{
  let (_,action,label,on)=RECIPES[i];let x=32+163*(i%2) as i16;
  result[i]=((x,offsets[i],153,24),action,label,on);i+=1;
 }
 result
};
#[cfg(not(feature="slint-about"))]
const RECOVERY:[LauncherChoice;5]=[
 c(32,168,UndoRecipes,b"UNDO SLOTS",b""),c(195,168,RedoRecipes,b"REDO SLOTS",b""),
 c(32,141,RecoveryBack,b"BACK",b""),c(195,141,ForgetRecovery,b"FORGET",b""),
 c(32,114,CompareRecipes,b"COMPARE A B",b""),
];
#[cfg(not(feature="slint-about"))]
pub(super) const RECIPE_COMPARE_INDEX:usize=4;
#[cfg(not(feature="slint-about"))]
const RECIPE_COMPARE:[LauncherChoice;2]=[c(32,87,CompareRecipesBack,b"BACK",b""),c(195,87,RecipeTokens,b"RGB TOKENS",b"")];
#[cfg(not(feature="slint-about"))]
pub(super) const RECIPE_TOKENS_INDEX:usize=1;
#[cfg(not(feature="slint-about"))]
const RECIPE_TOKENS:[LauncherChoice;1]=[c(32,87,RecipeTokensBack,b"BACK",b"")];
#[cfg(not(feature="slint-about"))]
const RECIPE_COMPARE_LARGE:[LauncherChoice;2]=[c(32,82,CompareRecipesBack,b"BACK",b""),c(195,82,RecipeTokens,b"RGB TOKENS",b"")];
#[cfg(not(feature="slint-about"))]
const RECIPE_TOKENS_LARGE:[LauncherChoice;1]=[c(32,82,RecipeTokensBack,b"BACK",b"")];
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

#[cfg(not(feature="slint-about"))]
const fn large_gallery(mut choices:[LauncherChoice;7])->[LauncherChoice;7]{
 // The original hitboxes already have full-height, nonoverlapping rows.
 // Shorten the candidate transfer label rather than crop its meaning.
 choices[5].2=b"TO STUDIO";choices
}
#[cfg(not(feature="slint-about"))]
const GALLERY_LIGHT_LARGE:[LauncherChoice;7]=large_gallery(GALLERY_LIGHT);
#[cfg(not(feature="slint-about"))]
const GALLERY_DARK_LARGE:[LauncherChoice;7]=large_gallery(GALLERY_DARK);

#[cfg(test)]
mod tests{
 use super::*;
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn five_wallpaper_modes_cycle_with_exact_symmetric_endpoints(){
  let mut draft=StyleSpec::default();
  for mode in 0..5{
   assert_eq!(draft.wallpaper,mode);
   for height in [480u32,800,1080,1600,801]{
    let span=height-1;
    for y in 0..height{
     let actual=draft.wallpaper_position(y,span);
     let expected=match mode{
      3|4=>{
       let distance=u64::from(if y<=span/2{y}else{span-y});
       let weighted=(distance*u64::from(span)/u64::from(span/2)) as u32;
       if mode==4{span-weighted}else{weighted}
      },
      _=>y,
     };
     assert_eq!(actual,expected);assert!(actual<=span);
     if mode>=3{assert_eq!(actual,draft.wallpaper_position(span-y,span));}
    }
    if mode>=3{
     assert_eq!(draft.wallpaper_position(0,span),if mode==3{0}else{span});
     assert_eq!(draft.wallpaper_position(span/2,span),if mode==3{span}else{0});
    }
   }
   draft.cycle_wallpaper();
  }
  assert_eq!(draft.wallpaper,0);
 }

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
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn symmetric_wallpaper_preview_recovery_and_recipe_do_not_change_other_style_tokens(){
  let mut theme=CrystalLight;let mut applied=StyleSpec::default();
  let mut s=Studio::new(theme,applied);s.action(Style,&mut theme,&mut applied);
  for _ in 0..3{s.action(Wallpaper,&mut theme,&mut applied);}
  assert_eq!(s.shown_style(applied).wallpaper,3);assert_eq!(applied.wallpaper,0);
  s.action(StyleHistory,&mut theme,&mut applied);s.action(StyleUndo,&mut theme,&mut applied);
  assert_eq!(s.draft.wallpaper,2);s.action(StyleRedo,&mut theme,&mut applied);assert_eq!(s.draft.wallpaper,3);
  s.action(StyleHistoryBack,&mut theme,&mut applied);s.action(ApplyStyle,&mut theme,&mut applied);
  assert_eq!(applied.wallpaper,3);assert_eq!(applied.status_tokens(),[b"AMBER".as_slice(),b"WALL HORIZON",b"CHROME STD",b"DOCK STD"]);
  s.action(Style,&mut theme,&mut applied);s.action(Wallpaper,&mut theme,&mut applied);
  assert_eq!(s.shown_style(applied).wallpaper,4);s.action(CancelStyle,&mut theme,&mut applied);
  assert_eq!(s.shown_style(applied).wallpaper,3);
  s.action(Style,&mut theme,&mut applied);s.action(Wallpaper,&mut theme,&mut applied);
  s.action(ApplyStyle,&mut theme,&mut applied);assert_eq!(applied.wallpaper,4);
  s.action(AppliedHistory,&mut theme,&mut applied);s.action(AppliedUndo,&mut theme,&mut applied);assert_eq!(applied.wallpaper,3);
  s.action(AppliedRedo,&mut theme,&mut applied);assert_eq!(applied.wallpaper,4);
  assert_eq!(applied.status_tokens(),[b"AMBER".as_slice(),b"WALL GLOW",b"CHROME STD",b"DOCK STD"]);
  s.action(AppliedHistoryBack,&mut theme,&mut applied);
  s.action(Style,&mut theme,&mut applied);s.action(Recipes,&mut theme,&mut applied);s.action(CaptureApplied,&mut theme,&mut applied);
  assert_eq!(s.recipes[0].unwrap().style.wallpaper,4);
  s.action(WorkshopBack,&mut theme,&mut applied);s.action(ResetStyle,&mut theme,&mut applied);s.action(ApplyStyle,&mut theme,&mut applied);
  assert_eq!(applied.wallpaper,0);
  s.action(Style,&mut theme,&mut applied);s.action(Recipes,&mut theme,&mut applied);s.action(ApplyRecipe,&mut theme,&mut applied);
  assert_eq!(applied.wallpaper,4);
 }
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn accent_gallery_transaction_keeps_draft_applied_and_recipe_independent(){
  let mut theme=CrystalLight;let mut applied=StyleSpec::default();let mut s=Studio::new(theme,applied);
  s.action(Style,&mut theme,&mut applied);s.action(AccentNext,&mut theme,&mut applied);
  assert_eq!(s.draft.accent(),(105,215,193));
  s.action(AccentGallery,&mut theme,&mut applied);
  s.action(AccentPick(4),&mut theme,&mut applied);
  assert_eq!(s.shown_style(applied).accent(),(38,181,184));assert_eq!(s.draft.accent(),(105,215,193));
  assert_eq!(applied.accent(),(247,159,60));
  assert!(!s.enabled(AccentPick(12)));s.action(AccentPick(12),&mut theme,&mut applied);
  s.action(AccentCancel,&mut theme,&mut applied);assert_eq!(s.shown_style(applied).accent(),(105,215,193));
  s.action(AccentGallery,&mut theme,&mut applied);s.action(AccentPick(11),&mut theme,&mut applied);
  s.action(AccentUse,&mut theme,&mut applied);assert_eq!(s.page,Page::Style);
  assert_eq!(s.shown_style(applied).accent(),(188,125,226));assert_eq!(applied.accent(),(247,159,60));
  s.action(ApplyStyle,&mut theme,&mut applied);assert_eq!(applied.accent(),(188,125,226));
  for a in [Style,Recipes,CaptureApplied,WorkshopBack,ResetStyle,ApplyStyle,Style,Recipes,ApplyRecipe]{
   s.action(a,&mut theme,&mut applied);
  }
  assert_eq!(applied.accent(),(188,125,226));
 }
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn style_history_recovers_only_actual_draft_edits_and_apply_closes_it(){
  let mut theme=CrystalLight;let mut applied=StyleSpec::default();let mut s=Studio::new(theme,applied);
  for a in [Style,AccentNext,Wallpaper,StyleHistory]{s.action(a,&mut theme,&mut applied);}
  assert_eq!(s.draft.wallpaper,1);assert!(s.enabled(StyleUndo));
  s.action(StyleUndo,&mut theme,&mut applied);assert_eq!(s.draft.wallpaper,0);assert!(s.enabled(StyleRedo));assert!(!s.enabled(StyleUndo));
  s.action(StyleRedo,&mut theme,&mut applied);assert_eq!(s.draft.wallpaper,1);
  s.action(StyleUndo,&mut theme,&mut applied);s.action(StyleHistoryBack,&mut theme,&mut applied);
  // Rejected/Cancelled preview does not consume redo; actual edit does.
  s.action(AccentGallery,&mut theme,&mut applied);s.action(AccentPick(5),&mut theme,&mut applied);s.action(AccentCancel,&mut theme,&mut applied);
  assert!(s.style_redo.is_some());s.action(Chrome,&mut theme,&mut applied);assert!(s.style_redo.is_none());
  assert!(!applied.crisp);s.action(StyleHistory,&mut theme,&mut applied);s.action(StyleUndo,&mut theme,&mut applied);
  assert!(!s.draft.crisp);assert!(s.style_redo.is_some());s.action(StyleHistoryBack,&mut theme,&mut applied);
  s.action(ApplyStyle,&mut theme,&mut applied);assert_eq!(applied.accent(),(105,215,193));
  assert!(s.style_undo.is_none()&&s.style_redo.is_none());
 }
 #[cfg(not(feature="slint-about"))]
 #[test]
 fn applied_history_records_only_real_pairs_including_recipe_apply(){
  let mut theme=CrystalLight;let mut applied=StyleSpec::default();let mut s=Studio::new(theme,applied);
  s.action(AppliedHistory,&mut theme,&mut applied);assert!(!s.enabled(AppliedUndo)&&!s.enabled(AppliedRedo));
  s.action(AppliedHistoryBack,&mut theme,&mut applied);s.action(Inspect,&mut theme,&mut applied);
  assert!(s.applied_history.undo.is_none());s.action(ApplyTheme,&mut theme,&mut applied);
  assert!(theme==CrystalDark);let previous=s.applied_history.undo;
  s.action(ApplyTheme,&mut theme,&mut applied);assert!(s.applied_history.undo==previous);
  for a in [Style,AccentNext,Wallpaper,ApplyStyle,AppliedHistory]{s.action(a,&mut theme,&mut applied);}
  let mint=applied;assert_eq!(mint.accent(),(105,215,193));
  s.action(AppliedUndo,&mut theme,&mut applied);assert!(theme==CrystalDark);assert!(applied==StyleSpec::default());
  assert!(!s.enabled(AppliedUndo)&&s.enabled(AppliedRedo));
  s.action(AppliedRedo,&mut theme,&mut applied);assert!(applied==mint);
  // A different actual apply supersedes recovery as one atomic pair.
  s.action(AppliedHistoryBack,&mut theme,&mut applied);
  for a in [Style,Recipes,CaptureApplied,WorkshopBack,ResetStyle,ApplyStyle,ApplyTheme,Style,Recipes,ApplyRecipe]{s.action(a,&mut theme,&mut applied);}
  let current=Recipe{theme,style:applied};assert!(theme==CrystalDark);assert!(applied==mint);
  let prior=s.applied_history.undo.unwrap();assert!(prior.theme!=theme);assert!(prior.style==StyleSpec::default());
  s.action(WorkshopBack,&mut theme,&mut applied);s.action(CancelStyle,&mut theme,&mut applied);s.action(AppliedHistory,&mut theme,&mut applied);
  s.action(AppliedUndo,&mut theme,&mut applied);assert!(theme==prior.theme);assert!(applied==prior.style);
  s.action(AppliedRedo,&mut theme,&mut applied);assert!(theme==current.theme);assert!(applied==current.style);
  assert!(s.recipes[0]==Some(current));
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

#[cfg(all(test,not(feature="slint-about")))]
mod contrast_tests{
 use super::*;
 use super::super::{Manager,HIGH_CONTRAST};
 #[test]
 fn token_contrast_matches_generated_report_and_style_role_remaps(){
  let expected=[
   [1168,1087,937,1048,829],[1517,1353,963,1215,755],
   [1245,1124,1011,1104,775],[1193,1112,1008,1105,679],
   [1561,1431,1169,1331,748],[1516,1377,1042,1250,672],
  ];
  for (theme,values) in THEMES.into_iter().zip(expected){
   let base=contrast_pairs(theme,StyleSpec::default());
   assert_eq!(base,values.map(|v|(v,true)));
   let style=StyleSpec{quiet_dock:true,crisp:true,..StyleSpec::default()};
   let mut palette=theme.palette();style.palette(&mut palette);
   assert_eq!(palette.dock,palette.shell);assert_eq!(palette.unfocused,palette.title);
   assert_eq!(contrast_pairs(theme,style),[base[0],base[0],base[2],base[2],base[4]]);
  }
  assert_eq!(&ratio_label((937,true)),b"09.37P");
  assert_eq!(&ratio_label((450,false)),b"04.50F"); // status is not inferred from the rounded value
  assert_eq!(&ratio_label((2100,true)),b"21.00P");
  assert_eq!(&color_hex((38,53,80)),b"263550");
  assert_eq!(contrast_colors(CrystalLight,StyleSpec::default(),0),Some(((38,53,80),(247,249,255))));
  let custom=StyleSpec{quiet_dock:true,crisp:true,..StyleSpec::default()};
  assert_eq!(contrast_colors(CrystalLight,custom,1),contrast_colors(CrystalLight,custom,0));
  assert_eq!(contrast_colors(CrystalLight,custom,3),contrast_colors(CrystalLight,custom,2));
  assert!(contrast_colors(CrystalLight,custom,5).is_none());
 }
 #[test]
 fn contrast_is_read_only_and_preserves_preview_pair_and_return_focus(){
  let mut theme=CrystalLight;let mut style=StyleSpec::default();let mut studio=Studio::new(theme,style);
  studio.action(Inspect,&mut theme,&mut style);
  let pair=(studio.baseline,studio.candidate,studio.inspect,studio.baseline_on);
  assert!(studio.shown_theme(theme)==CrystalDark);
  studio.action(Contrast,&mut theme,&mut style);
  assert_eq!(studio.page,Page::Contrast);
  assert!(studio.shown_theme(theme)==CrystalDark);
  assert_eq!(studio.choices().len(),8);
  studio.action(ContrastSummary,&mut theme,&mut style);assert_eq!(studio.page,Page::ContrastSummary);
  assert!(studio.shown_theme(theme)==CrystalDark);
  studio.action(ContrastSummaryBack,&mut theme,&mut style);assert_eq!(studio.page,Page::Contrast);
  studio.action(ContrastRole(4),&mut theme,&mut style);assert_eq!(studio.page,Page::ContrastDetail(4));
  studio.action(ContrastDetailBack,&mut theme,&mut style);assert_eq!(studio.page,Page::Contrast);
  studio.action(ContrastBack,&mut theme,&mut style);
  assert!(studio.page==Page::Compare&&studio.shown_theme(theme)==CrystalDark);
  assert!(studio.baseline==pair.0&&studio.candidate==pair.1&&studio.inspect==pair.2&&studio.baseline_on==pair.3);
  assert!(theme==CrystalLight&&style==StyleSpec::default());
 }
 fn fixture(w:u16,h:u16)->Manager{
  let mut b=[0;64];b[..4].copy_from_slice(b"IWM1");b[4..8].copy_from_slice(&1u32.to_le_bytes());b[8..10].copy_from_slice(&w.to_le_bytes());b[10..12].copy_from_slice(&h.to_le_bytes());b[12]=1;
  for (at,x,y) in [(16,45u16,75u16),(32,290,170)]{for (off,v) in [(0,x),(2,y),(4,320),(6,240)]{b[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}b[at+8]=1;}
  b[48..50].copy_from_slice(&(w-8).to_le_bytes());b[50..52].copy_from_slice(&100u16.to_le_bytes());Manager::new(&b).unwrap()
 }
 fn click(m:&mut Manager,x:u16,y:u16){
  for down in [1,0]{let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();m.control(&[b'M',a,b,c,d,down]).unwrap();}
 }
 #[test]
 fn symmetric_wallpaper_actual_frame_preserves_window_geometry_and_flat_accessibility(){
  use super::super::FLAT_WALLPAPER;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let geometry=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   click(&mut m,245,h-102);assert_eq!(m.studio.unwrap().page,Page::Style);
   for _ in 0..3{click(&mut m,100,h-157);}
   assert_eq!(m.studio.unwrap().draft.wallpaper,3);
   let color=|m:&Manager,y:u16|{let mut line=vec![0;usize::from(w)];
    m.render_row(y,&mut line,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();line[usize::from(w-2)]};
   let top=m.theme.palette().top;let bottom=m.theme.palette().bottom;
   let rgb=|(r,g,b):Rgb|(r<<16)|(g<<8)|b;
   assert_eq!(color(&m,h/2),rgb(bottom));
   assert_eq!(color(&m,65),color(&m,h-66));
   let old=color(&m,h/2);
   click(&mut m,100,h-157);assert_eq!(m.studio.unwrap().draft.wallpaper,4);
   assert_eq!(color(&m,h/2),rgb(top));assert_ne!(color(&m,h/2),old);
   assert_eq!(color(&m,65),color(&m,h-66));
   m.access|=FLAT_WALLPAPER;
   for row in [65,h/2,h-66]{assert_eq!(color(&m,row),rgb(top));}
   m.access&=!FLAT_WALLPAPER;assert_eq!(color(&m,h/2),rgb(top));
   assert_eq!(m.frame.windows,geometry);assert_eq!(m.style.wallpaper,0);
   click(&mut m,100,h-102);assert_eq!(m.style.wallpaper,0);
   click(&mut m,245,h-102);
   for _ in 0..3{click(&mut m,100,h-157);}
   click(&mut m,245,h-102);assert_eq!(m.style.wallpaper,3);
   assert_eq!(color(&m,h/2),rgb(bottom));assert_eq!(m.frame.windows,geometry);
  }
 }
 #[test]
 fn accent_gallery_native_swatches_preview_and_cancel_fit_both_viewports(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   click(&mut m,245,h-102);assert_eq!(m.studio.unwrap().page,Page::Style);
   click(&mut m,245,h-184);assert_eq!(m.studio.unwrap().draft.accent(),(105,215,193));
   click(&mut m,100,h-205);assert_eq!(m.studio.unwrap().page,Page::AccentGallery);
   click(&mut m,190,h-172);assert_eq!(m.studio.unwrap().accent_candidate,4);
   assert_eq!(m.studio.unwrap().shown_style(m.style).accent(),(38,181,184));
   assert_eq!(m.style.accent(),(247,159,60));
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for access in [0,HIGH_CONTRAST]{
    m.access=access;
    for (index,&(_,color)) in ACCENTS.iter().enumerate(){
     let x=[32,141,250][index%3]+84;let y=h-[211,183,155,127][index/3]+9;
     let mut rgb=vec![0;w as usize];m.render_row(y,&mut rgb,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     assert_eq!(rgb[x],color.0<<16|color.1<<8|color.2,"swatch {index} {w}");
    }
    let mut rgb=vec![0;w as usize];m.render_row(h-230,&mut rgb,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert_eq!(rgb[43],0x69d7c1);assert_eq!(rgb[206],0x26b5b8);
   }
   m.access=0;click(&mut m,100,h-76);assert_eq!(m.studio.unwrap().page,Page::Style);
   assert_eq!(m.studio.unwrap().draft.accent(),(105,215,193));assert_eq!(m.launcher_focus,Some(ACCENT_GALLERY_INDEX));
   click(&mut m,100,h-205);click(&mut m,300,h-116);click(&mut m,300,h-76);
   assert_eq!(m.studio.unwrap().draft.accent(),(188,125,226));assert_eq!(m.style.accent(),(247,159,60));
   click(&mut m,245,h-102);assert_eq!(m.style.accent(),(188,125,226));
   assert_eq!(m.frame.windows,windows);assert_eq!(m.front(),1);
  }
 }
 #[test]
 fn accent_detail_reports_effective_rgb_without_mutating_gallery_candidate(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   click(&mut m,245,h-102);click(&mut m,100,h-205);click(&mut m,190,h-172);click(&mut m,190,h-76);
   assert_eq!(m.studio.unwrap().page,Page::AccentDetail);assert_eq!(m.studio.unwrap().accent_candidate,4);
   let original=m.style;let windows=m.frame.windows;
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,cool,ink,hex,why,rgb) in [
    (0,false,0x263550,b"26B5B8".as_slice(),b"DRAFT TOKEN ACTIVE".as_slice(),0x26b5b8),
    (HIGH_CONTRAST,false,0xffffff,b"F79F3C",b"HIGH CONTRAST OVERRIDE",0xf79f3c),
    (HIGH_CONTRAST,true,0xffffff,b"69D8FF",b"COOL FOCUS OVERRIDE",0x69d8ff)
   ]{
    m.access=access;
    let current=m.access_tools.cool();if current!=cool{m.access_tools.apply(super::super::desktop_accessibility_extra::COOL_ACCENT,&mut m.launcher_focus);}
    for (x,off,label,span) in [(165,231,b"26B5B8".as_slice(),96),(165,175,hex,96),(42,150,why,300)]{
     for y in h-off..h-off+14{
      let mut actual=vec![0;usize::from(w)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];SceneRow{y:y as i32,pixels:&mut expected}.text(x as i32,(h-off)as i32,label,ink);
      assert!(actual[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{label:?} {w}");
     }
    }
    let mut actual=vec![0;usize::from(w)];m.render_row(h-174,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert_eq!(actual[307],rgb);
    assert!(m.style==original);assert_eq!(m.studio.unwrap().accent_candidate,4);
   }
   click(&mut m,100,h-76);assert_eq!(m.studio.unwrap().page,Page::AccentGallery);
   assert_eq!(m.launcher_focus,Some(ACCENT_INFO_INDEX));assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn accent_gallery_and_detail_large_labels_have_exact_relocated_focus_and_tokens(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   click(&mut m,245,h-102);click(&mut m,100,h-205);
   for code in [super::super::desktop_accessibility_extra::LARGE_LABELS,super::super::desktop_accessibility_extra::OUTLINE_FOCUS,super::super::desktop_accessibility_extra::COOL_ACCENT]{
    m.access_tools.apply(code,&mut m.launcher_focus);
   }
   // Lower two rows of the moved targets are not in the normal geometry.
   click(&mut m,190,h-182);assert_eq!(m.studio.unwrap().accent_candidate,1);
   click(&mut m,190,h-156);assert_eq!(m.studio.unwrap().accent_candidate,4);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   m.control(b"K\t").unwrap();
   for line in [h-205,h-183]{
    let mut pixels=vec![0;usize::from(w)];m.render_row(line,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert_eq!(pixels[80],0x69d8ff);
   }
   click(&mut m,190,h-76);assert_eq!(m.studio.unwrap().page,Page::AccentDetail);
   m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,text,span) in [(165,231,b"26B5B8".as_slice(),132),(165,175,b"69D8FF",132),(42,150,b"COOL FOCUS OVERRIDE",306)]{
     let scale=if text.len()*18<=span{3}else{2};let pitch=scale*6;
     for dy in 0..21{
      let mut pixels=vec![0;usize::from(w)];m.render_row(h-off+dy as u16,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{
       let cell=dx/pitch;let bit=dx%pitch;
       let lit=cell<text.len()&&bit<scale*5&&super::super::font::glyph(text[cell])[dy/3]&(1<<(4-bit/scale))!=0;
       assert_eq!(pixels[x+dx]==ink,lit,"{w} {text:?} {dy} {dx}");
      }
     }
    }
   }
   click(&mut m,100,h-76);assert_eq!(m.studio.unwrap().page,Page::AccentGallery);
   assert_eq!(m.launcher_focus,Some(ACCENT_INFO_INDEX));
  }
 }
 #[test]
 fn style_history_native_preview_pixels_and_routes_preserve_applied_style(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let applied=m.style;let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,245,h-102);
   click(&mut m,245,h-184);click(&mut m,100,h-157);assert_eq!(m.studio.unwrap().draft.wallpaper,1);
   click(&mut m,245,h-205);assert_eq!(m.studio.unwrap().page,Page::StyleHistory);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,text,span) in [(42,207,b"WALL REVERSE".as_slice(),144),(205,207,b"WALL GRAD",144)]{
     for y in h-off..h-off+14{
      let mut actual=vec![0;usize::from(w)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];SceneRow{y:y as i32,pixels:&mut expected}.text(x as i32,(h-off)as i32,text,ink);
      assert!(actual[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)));
     }
    }
   }
   m.access=0;m.control(b"K\t").unwrap();assert_eq!(m.studio.unwrap().draft.wallpaper,1);
   m.control(b"K\n").unwrap();assert_eq!(m.studio.unwrap().draft.wallpaper,0);assert!(m.style==applied);
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();assert_eq!(m.studio.unwrap().draft.wallpaper,1);
   click(&mut m,100,h-76);assert_eq!(m.studio.unwrap().page,Page::Style);assert_eq!(m.launcher_focus,Some(STYLE_HISTORY_INDEX));
   assert!(m.style==applied);assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn style_compare_reports_exact_pending_changes_without_applying_or_consuming_history(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let applied=m.style;let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,245,h-102);
   click(&mut m,245,h-184);click(&mut m,100,h-157);click(&mut m,245,h-157);click(&mut m,100,h-130);
   click(&mut m,245,h-205);click(&mut m,245,h-76);assert_eq!(m.studio.unwrap().page,Page::StyleCompare);
   let before=m.studio.unwrap();assert_eq!(before.style_difference_count(applied),4);assert!(m.style==applied);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,text,span) in [(42,207,b"WALL GRAD".as_slice(),144),(205,207,b"WALL REVERSE",144),(42,126,b"4 CHANGED",120)]{
     for y in h-off..h-off+14{
      let mut actual=vec![0;usize::from(w)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];SceneRow{y:y as i32,pixels:&mut expected}.text(x as i32,(h-off)as i32,text,ink);
      assert!(actual[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)));
     }
    }
   }
   m.control(b"K\n").unwrap();assert!(m.style==applied);assert_eq!(m.studio.unwrap().page,Page::StyleCompare);
   click(&mut m,100,h-76);assert_eq!(m.launcher_focus,Some(STYLE_COMPARE_INDEX));
   assert!(m.studio.unwrap().style_undo==before.style_undo);assert!(m.studio.unwrap().style_redo==before.style_redo);
   assert!(m.style==applied);assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn enlarged_theme_compare_preview_base_apply_and_recovery_keep_exact_identity(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let original=m.theme;let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   assert_eq!(m.studio.unwrap().page,Page::Compare);
   for (i,&(rect,action,label,on)) in COMPARE_LARGE.iter().enumerate(){
    let (_,old,old_label,old_on)=COMPARE[i];
    assert!(matches!((action,old),(LauncherAction::Studio(a),LauncherAction::Studio(b)) if a==b));
    assert_eq!((label,on),(old_label,old_on));
    let (x,top,width,height)=rect;
    assert_eq!(height,24);
    for &((cx,cy,cw,ch),_,_,_) in &COMPARE_LARGE[i+1..]{
     assert!(x+width<=cx||cx+cw<=x||top-height>=cy||cy-ch>=top);
    }
   }
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   let mut colors=vec![0;usize::from(w)];m.render_row(h-220,&mut colors,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   assert_eq!([colors[143],colors[158],colors[173]],[0xdbe7fc,0xf7f9ff,0x534191]);
   assert_eq!(colors[321],0x141e34);
   click(&mut m,245,h-169);assert!(m.studio.unwrap().candidate==MinimalPearl);
   click(&mut m,100,h-143);assert!(m.studio.unwrap().inspect&&m.studio.unwrap().shown_theme(m.theme)==MinimalPearl);
   assert!(m.theme==original);
   click(&mut m,245,h-65);assert!(m.studio.unwrap().baseline_on&&!m.studio.unwrap().inspect);
   click(&mut m,100,h-143);assert!(m.studio.unwrap().inspect&&!m.studio.unwrap().baseline_on);
   click(&mut m,245,h-117);assert!(m.theme==MinimalPearl);
   click(&mut m,245,h-195);assert_eq!(m.studio.unwrap().page,Page::AppliedHistory);
   click(&mut m,100,h-98);assert!(m.theme==original);
   click(&mut m,100,h-70);assert_eq!(m.studio.unwrap().page,Page::Compare);
   assert_eq!(m.launcher_focus,Some(APPLIED_HISTORY_INDEX));assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn enlarged_recipe_slots_keep_explicit_preview_apply_and_separate_recovery(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let applied=m.style;let theme=m.theme;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,245,h-102);click(&mut m,245,h-168);click(&mut m,100,h-142);
   click(&mut m,100,h-64);assert_eq!(m.studio.unwrap().page,Page::Recipes);
   assert!(m.studio.unwrap().recipes[0].is_none());
   click(&mut m,100,h-142);
   assert!(m.studio.unwrap().recipes[0]==Some(Recipe{theme,style:applied}));
   click(&mut m,245,h-168);click(&mut m,245,h-142);
   let saved=m.studio.unwrap().recipes[1].unwrap();
   assert_eq!(saved.style.accent,1);assert_eq!(saved.style.wallpaper,1);
   assert!(m.theme==theme&&m.style==applied);
   click(&mut m,100,h-116);assert!(m.studio.unwrap().preview==Some(saved));
   assert!(m.studio.unwrap().shown_style(applied)==saved.style);
   click(&mut m,245,h-116);assert!(m.studio.unwrap().preview.is_none());
   assert!(m.style==applied&&m.theme==theme);
   click(&mut m,245,h-90);assert!(m.style==saved.style&&m.theme==saved.theme);
   click(&mut m,245,h-194);assert_eq!(m.studio.unwrap().page,Page::RecipeRecovery);
   let shelf=m.studio.unwrap().shelf;
   click(&mut m,100,h-103);assert_eq!(m.studio.unwrap().page,Page::RecipeCompare);
   click(&mut m,245,h-70);assert_eq!(m.studio.unwrap().page,Page::RecipeTokens);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0xecf6ff),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (idx,(left,right)) in [(b"DBE7FC",b"1B2644"),(b"F6E9F8",b"0D152A"),(b"F7F9FF",b"141E34"),(b"ECF1FD",b"1C2742"),(b"534191",b"395099"),(b"F79F3C",b"69D7C1")].into_iter().enumerate(){
     let off=230-24*idx as u16;
     for (x,text) in [(162,left),(264,right)]{
      for y in h-off..h-off+21{
       let mut actual=vec![0;usize::from(w)];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       let mut expected=vec![0;usize::from(w)];
       super::super::dock_quick::fitted_label(&mut SceneRow{y:y as i32,pixels:&mut expected},x as i32,(h-off)as i32,90,text,true,ink);
       assert!(actual[x..x+90].iter().zip(&expected[x..x+90]).all(|(&a,&b)|(a==ink)==(b==ink)),"{w} {text:?} {y}");
      }
     }
    }
   }
   m.access=0;
   click(&mut m,100,h-70);assert_eq!(m.studio.unwrap().page,Page::RecipeCompare);assert_eq!(m.launcher_focus,Some(RECIPE_TOKENS_INDEX));
   click(&mut m,100,h-70);assert_eq!(m.studio.unwrap().page,Page::RecipeRecovery);assert_eq!(m.launcher_focus,Some(RECIPE_COMPARE_INDEX));
   let now=m.studio.unwrap();assert!(now.shelf.undo==shelf.undo&&now.shelf.redo==shelf.redo);
   assert!(m.style==saved.style&&m.theme==saved.theme);
   click(&mut m,100,h-157); // Undo last slot capture, not applied style.
   assert!(m.studio.unwrap().recipes[1].is_none());
   assert!(m.style==saved.style&&m.theme==saved.theme);
  }
 }
 #[test]
 fn enlarged_theme_gallery_keeps_full_labels_six_real_theme_samples_and_private_preview(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let applied=m.theme;let base_style=m.style;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,245,h-102);click(&mut m,245,h-64);
   assert_eq!(m.studio.unwrap().page,Page::Gallery);
   for (dark,themes) in [(false,LIGHT),(true,DARK)]{
    assert_eq!(m.studio.unwrap().dark,dark);
    for (i,theme) in themes.into_iter().enumerate(){
     let (x,y)=if i==0{(100,h-184)}else if i==1{(245,h-184)}else{(100,h-157)};
     click(&mut m,x,y);
     assert!(m.studio.unwrap().gallery_theme()==theme);
     let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
     let p=theme.palette();
     let mut line=vec![0;usize::from(w)];m.render_row(h-220,&mut line,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     for (idx,(r,g,b)) in [p.top,p.bottom,p.shell,p.button,p.ink].into_iter().enumerate(){
      assert_eq!(line[154+39*idx],r<<16|g<<8|b);
     }
     click(&mut m,100,h-130);
     assert!(m.studio.unwrap().shown_theme(m.theme)==theme);assert!(m.theme==applied);
     click(&mut m,100,h-130);
     assert!(m.studio.unwrap().shown_theme(m.theme)==applied);
    }
    if !dark{click(&mut m,245,h-157);}
   }
   click(&mut m,245,h-130);assert_eq!(m.studio.unwrap().page,Page::Compare);
   assert!(m.studio.unwrap().candidate==WorkgridFocus);
   assert!(m.theme==applied);assert!(m.style==base_style);
  }
 }
 #[test]
 fn enlarged_style_controls_fit_disjoint_hitboxes_and_preserve_every_action(){
  for (i,&((left,bottom,width,height),action,label,on)) in STYLE_LARGE.iter().enumerate(){
   let (_,old,old_label,old_on)=STYLE_NATIVE[i];
   match (action,old){
    (LauncherAction::Studio(a),LauncherAction::Studio(b))=>assert!(a==b),
    _=>panic!("style action identity"),
   }
   assert_eq!((label,on),(old_label,old_on));
   assert_eq!(height,24);assert!(bottom<=205&&bottom-height>=51);
   for shown in [label,on]{
    let usable=i32::from(width)-20;
    let len=shown.len() as i32;let scale=if len*18<=usable{3}else{2};
    let pitch=if len*scale*6<=usable{scale*6}else{scale*5+1};
    assert!(len==0||(len-1)*pitch+5*scale<=usable);
   }
   for &((x,y,w,h),_,_,_) in &STYLE_LARGE[i+1..]{
    assert!(left+width<=x||x+w<=left||bottom-height>=y||y-h>=bottom);
   }
  }
 }
 #[test]
 fn enlarged_style_keyboard_mouse_draft_and_accessible_color_tokens_are_exact(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let applied=m.style;let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,245,h-102);
   assert_eq!(m.studio.unwrap().page,Page::Style);
   click(&mut m,245,h-168);assert_eq!(m.studio.unwrap().draft.accent,1);
   for _ in 0..3{click(&mut m,100,h-142);}
   assert_eq!(m.studio.unwrap().draft.wallpaper,3);
   assert!(m.style==applied);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,text,span) in [(42,254,b"FOCUS ACCENT".as_slice(),145),(205,254,b"WALLPAPER",145),(65,231,b"MINT",120),(205,231,b"HORIZON",100),(310,231,b"4/5",42)]{
     for y in h-off..h-off+21{
      let mut pixels=vec![0;usize::from(w)];m.render_row(y,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];
      super::super::dock_quick::fitted_label(&mut SceneRow{y:y as i32,pixels:&mut expected},x as i32,(h-off)as i32,span as i32,text,true,ink);
      assert!(pixels[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{w} {text:?} {y}");
     }
    }
   }
   click(&mut m,245,h-194);assert_eq!(m.studio.unwrap().page,Page::StyleHistory);
   click(&mut m,100,h-90);assert_eq!(m.studio.unwrap().page,Page::Style);
   assert_eq!(m.launcher_focus,Some(STYLE_HISTORY_INDEX));
   click(&mut m,100,h-90);assert_eq!(m.studio.unwrap().page,Page::Compare);assert!(m.style==applied);
   assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn style_recovery_large_labels_use_actual_access_and_relocated_controls(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let applied=m.style;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,245,h-102);
   click(&mut m,245,h-184);click(&mut m,100,h-157);click(&mut m,245,h-205);
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,245,h-90);assert_eq!(m.studio.unwrap().page,Page::StyleCompare);
   let before=m.studio.unwrap();assert_eq!(before.style_difference_count(applied),2);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,label,span) in [(42,249,b"APPLIED".as_slice(),145),(205,199,b"WALL REVERSE",145),(42,118,b"2 CHANGED",285)]{
     for y in h-off..h-off+21{
      let mut pixels=vec![0;usize::from(w)];m.render_row(y,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];
      super::super::dock_quick::fitted_label(&mut SceneRow{y:y as i32,pixels:&mut expected},x as i32,(h-off)as i32,span as i32,label,true,ink);
      assert!(pixels[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{w} {label:?} {y}");
     }
    }
   }
   click(&mut m,100,h-90);assert_eq!(m.studio.unwrap().page,Page::StyleHistory);assert_eq!(m.launcher_focus,Some(STYLE_COMPARE_INDEX));
   click(&mut m,100,h-122);assert_eq!(m.studio.unwrap().draft.wallpaper,0);assert!(m.style==applied);
   click(&mut m,245,h-122);assert!(m.studio.unwrap().draft==before.draft);assert!(m.style==applied);
   click(&mut m,100,h-90);assert_eq!(m.studio.unwrap().page,Page::Style);assert_eq!(m.launcher_focus,Some(STYLE_HISTORY_INDEX));
  }
 }
 #[test]
 fn applied_history_native_route_restores_pair_across_studio_reopen(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);
   m.apply_direct_theme(CrystalDark);m.apply_direct_theme(CrystalDark);
   click(&mut m,84,h-57);assert!(m.theme==CrystalDark);
   click(&mut m,270,h-51);assert_eq!(m.studio.unwrap().page,Page::AppliedHistory);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0xecf6ff),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,label,span) in [(42,231,b"DARK".as_slice(),144),(205,231,b"LIGHT",144)]{
     for y in h-off..h-off+14{
      let mut pixels=vec![0;usize::from(w)];m.render_row(y,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];SceneRow{y:y as i32,pixels:&mut expected}.text(x as i32,(h-off)as i32,label,ink);
      assert!(pixels[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)));
     }
    }
   }
   m.access=0;click(&mut m,100,h-108);assert!(m.theme==CrystalLight);
   click(&mut m,245,h-108);assert!(m.theme==CrystalDark);
   click(&mut m,100,h-76);assert_eq!(m.launcher_focus,Some(APPLIED_HISTORY_INDEX));
   m.control(b"Ka").unwrap();m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   click(&mut m,270,h-51);assert!(m.studio.unwrap().enabled(AppliedUndo));
   click(&mut m,100,h-108);assert!(m.theme==CrystalLight);assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn applied_recovery_preview_is_live_but_cancel_or_close_does_not_apply(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);m.apply_direct_theme(CrystalDark);click(&mut m,84,h-57);
   click(&mut m,270,h-51);let before=m.studio.unwrap().applied_history.undo;
   assert!(m.theme==CrystalDark);assert!(m.studio.unwrap().shown_theme(m.theme)==CrystalDark);
   click(&mut m,245,h-76);
   assert!(m.theme==CrystalDark);assert!(m.studio.unwrap().shown_theme(m.theme)==CrystalLight);
   assert!(m.studio.unwrap().applied_history.undo==before);
   let mut row=vec![0;usize::from(w)];m.render_row(4,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   assert_eq!(row[usize::from(w)-6],0xf7f9ff);
   click(&mut m,245,h-76);assert!(m.studio.unwrap().shown_theme(m.theme)==CrystalDark);
   m.render_row(4,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();assert_eq!(row[usize::from(w)-6],0x141e34);
   click(&mut m,245,h-76);m.control(b"Ka").unwrap();assert!(m.theme==CrystalDark);assert!(m.studio.is_none());
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,270,h-51);
   assert!(m.studio.unwrap().applied_history.undo==before);assert!(m.studio.unwrap().applied_preview.is_none());
   click(&mut m,245,h-76);click(&mut m,100,h-108);assert!(m.theme==CrystalLight);assert!(m.studio.unwrap().applied_preview.is_none());
   click(&mut m,245,h-76);assert!(m.studio.unwrap().shown_theme(m.theme)==CrystalDark);assert!(m.theme==CrystalLight);
   click(&mut m,245,h-108);assert!(m.theme==CrystalDark);assert!(m.studio.unwrap().applied_preview.is_none());
   assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn applied_recovery_large_labels_make_preview_and_confirm_controls_readable(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);m.control(b"Ka").unwrap();click(&mut m,84,h-90);
   m.apply_direct_theme(CrystalDark);click(&mut m,84,h-57);click(&mut m,270,h-51);
   m.access_tools.apply(super::super::desktop_accessibility_extra::LARGE_LABELS,&mut m.launcher_focus);
   // These clicks are outside the old normal-height bottom edges.
   click(&mut m,245,h-61);assert!(m.studio.unwrap().applied_preview_active());assert!(m.theme==CrystalDark);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,off,label,span) in [(36,281,b"LIVE PREVIEW".as_slice(),156),(42,226,b"DARK",145),(205,226,b"LIGHT",145),(42,134,b"DOCK STD",145)]{
     for y in h-off..h-off+21{
      let mut pixels=vec![0;usize::from(w)];m.render_row(y,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;usize::from(w)];
      super::super::dock_quick::fitted_label(&mut SceneRow{y:y as i32,pixels:&mut expected},x as i32,(h-off)as i32,span as i32,label,true,ink);
      assert!(pixels[x..x+span].iter().zip(&expected[x..x+span]).all(|(&a,&b)|(a==ink)==(b==ink)),"{w} {label:?} {y}");
     }
    }
   }
   click(&mut m,100,h-88);assert!(!m.studio.unwrap().applied_preview_active());assert!(m.theme==CrystalLight);
   click(&mut m,245,h-88);assert!(m.theme==CrystalDark);
   click(&mut m,100,h-61);assert_eq!(m.studio.unwrap().page,Page::Compare);assert_eq!(m.launcher_focus,Some(APPLIED_HISTORY_INDEX));
  }
 }
 #[test]
 fn direct_theme_key_records_recovery_even_while_studio_is_open(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let style=m.style;
   m.control(b"Ka").unwrap();m.control(b"Kt").unwrap();assert!(m.theme==CrystalDark);
   click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,270,h-51);
   assert!(m.studio.unwrap().enabled(AppliedUndo));
   assert!(m.studio.unwrap().applied_history.undo.unwrap().theme==CrystalLight);
   click(&mut m,245,h-76);assert!(m.studio.unwrap().applied_preview_active());assert!(m.theme==CrystalDark);
   m.control(b"Kt").unwrap();assert!(m.theme==CrystalLight);assert!(!m.studio.unwrap().applied_preview_active());
   assert!(m.studio.unwrap().applied_history.undo.unwrap().theme==CrystalDark);
   click(&mut m,100,h-108);assert!(m.theme==CrystalDark);assert!(m.style==style);
   m.control(b"Ka").unwrap();m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,270,h-51);
   assert!(m.studio.unwrap().enabled(AppliedRedo));click(&mut m,245,h-108);assert!(m.theme==CrystalLight);
  }
 }
 #[test]
 fn saved_recipe_compare_shows_exact_style_and_swatch_without_mutating_either_slot(){
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   click(&mut m,245,h-102);click(&mut m,86,h-76);
   click(&mut m,86,h-157); // Capture applied Light (A).
   click(&mut m,245,h-184); // B.
   // Set an exact distinct saved draft through the existing style model.
   let studio=m.studio.as_mut().unwrap();
   studio.draft=StyleSpec{accent:2,wallpaper:1,crisp:true,quiet_dock:true};
   click(&mut m,245,h-157); // Capture candidate Dark with style (B).
   click(&mut m,245,h-210); // Recovery.
   let saved=m.studio.unwrap();
   click(&mut m,90,h-102);
   assert_eq!(m.studio.unwrap().page,Page::RecipeCompare);
   assert_eq!(m.studio.unwrap().slot,1);
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();
   m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,offset,label,count) in [(110,229,b"LIGHT".as_slice(),72),(273,229,b"DARK",72),
       (90,209,b"AMBER",60),(253,209,b"ROSE",60),(42,189,b"WALL GRAD",144),(205,189,b"WALL REVERSE",144),
       (42,169,b"CHROME STD",144),(205,169,b"CHROME CRISP",144),(42,149,b"DOCK STD",144),(205,149,b"DOCK QUIET",144),
       (42,108,b"APPLIED",132),(205,108,b"DIFFERS",132)]{
     for y in h-offset..h-offset+14{
      let mut actual=vec![0;w as usize];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      let mut expected=vec![0;w as usize];SceneRow{y:y as i32,pixels:&mut expected}.text(x as i32,(h-offset)as i32,label,ink);
      assert!(actual[x..x+count].iter().zip(&expected[x..x+count]).all(|(&a,&b)|(a==ink)==(b==ink)),"{label:?} {w}x{h}");
     }
    }
    let mut actual=vec![0;w as usize];m.render_row(h-122,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    for (x,recipe) in [(42,saved.recipes[0].unwrap()),(205,saved.recipes[1].unwrap())]{
     let mut p=recipe.theme.palette();recipe.style.palette(&mut p);
     for (i,(r,g,b)) in [p.top,p.bottom,p.shell,p.dock,p.button].into_iter().enumerate(){
      assert_eq!(actual[x+i*26+5],r<<16|g<<8|b);
     }
    }
   }
   // Token inspector uses the same style-transformed swatches, not bare theme colors.
   click(&mut m,245,h-76);
   assert_eq!(m.studio.unwrap().page,Page::RecipeTokens);
   let old=m.studio.unwrap();
   let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();
   m.control(&[b'M',a,b,c,d,0]).unwrap();
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    for (x,recipe) in [(162,saved.recipes[0].unwrap()),(264,saved.recipes[1].unwrap())]{
     let mut p=recipe.theme.palette();recipe.style.palette(&mut p);
     for (i,color) in [p.top,p.bottom,p.shell,p.dock,p.button,recipe.style.accent()].into_iter().enumerate(){
      let label=color_hex(color);let top=h-220+20*i as u16;
      for y in top..top+14{
       let mut actual=vec![0;w as usize];m.render_row(y,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       let mut expected=vec![0;w as usize];SceneRow{y:y as i32,pixels:&mut expected}.text(x,top as i32,&label,ink);
       let x=x as usize;assert!(actual[x..x+72].iter().zip(&expected[x..x+72]).all(|(&a,&b)|(a==ink)==(b==ink)));
      }
     }
    }
   }
   assert!(m.studio.unwrap().recipes==old.recipes);
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.studio.unwrap().page,Page::RecipeCompare);assert_eq!(m.launcher_focus,Some(RECIPE_TOKENS_INDEX));
   // Separate Back action returns to exact new entry, not an apply.
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.studio.unwrap().page,Page::RecipeRecovery);assert_eq!(m.launcher_focus,Some(RECIPE_COMPARE_INDEX));
   let now=m.studio.unwrap();
   assert!(now.recipes==saved.recipes&&now.shelf.undo==saved.shelf.undo&&now.shelf.redo==saved.shelf.redo);
   assert!(m.theme==CrystalLight&&m.style==StyleSpec::default());assert_eq!(m.frame.windows,windows);
  }
 }
 #[test]
 fn empty_recipe_tokens_never_substitute_an_applied_palette(){
  let mut studio=Studio::new(CrystalLight,StyleSpec::default());
  let mut theme=CrystalLight;let mut style=StyleSpec::default();
  studio.action(RecipeRecovery,&mut theme,&mut style);studio.action(CompareRecipes,&mut theme,&mut style);
  studio.action(RecipeTokens,&mut theme,&mut style);assert_eq!(studio.page,Page::RecipeTokens);
  for height in [480,800]{
   for i in 0..6{
    let top=height-220+20*i;
    for y in top..top+14{
     let mut actual=[0;360];studio.render_recipe_tokens(&mut SceneRow{y,pixels:&mut actual},height,0x263550);
     let mut expected=[0;360];let mut row=SceneRow{y,pixels:&mut expected};
     for x in [162,264]{row.text(x,top,b"NONE",0x263550);}
     for x in [162,264]{assert_eq!(&actual[x..x+72],&expected[x..x+72]);}
    }
   }
  }
  studio.action(RecipeTokensBack,&mut theme,&mut style);
  assert_eq!(studio.page,Page::RecipeCompare);assert!(studio.recipes==[None;2]);
  assert!(studio.shelf.undo.is_none()&&studio.shelf.redo.is_none()&&theme==CrystalLight&&style==StyleSpec::default());
 }
 #[test]
 fn contrast_summary_uses_existing_pairs_and_returns_without_applying(){
  use super::super::desktop_accessibility_extra::LARGE_LABELS;
  assert_eq!(contrast_summary([(449,false),(450,true),(449,false),(700,true),(900,true)]),(0,3));
  assert_eq!(contrast_summary(contrast_pairs(CrystalLight,StyleSpec::default())),(4,5));
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;let original=m.style;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   click(&mut m,155,h-211);
   for large in [false,true]{
    if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
    click(&mut m,270,h-57);
    assert_eq!(m.studio.unwrap().page,Page::ContrastSummary);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (x,off,label) in [(42,180,b"5/5".as_slice()),(205,180,b"5/5"),(42,134,b"ACTION"),(205,134,b"ACTION"),(42,111,b"08.29P"),(205,111,b"07.55P")]{
      for dy in 0..if large{21}else{14}{
       let mut expected=vec![0;w as usize];
       super::super::dock_quick::fitted_label(&mut SceneRow{y:i32::from(h-off)+dy,pixels:&mut expected},x,i32::from(h-off),145,label,large,ink);
       let mut actual=vec![0;w as usize];
       m.render_row(h-off+dy as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       assert!(actual[x as usize..x as usize+145].iter().zip(&expected[x as usize..x as usize+145]).all(|(&a,&b)|(a==ink)==(b==ink)));
      }
     }
    }
    for (next,x,focus) in [(false,190,1),(true,296,2)]{
     click(&mut m,x,h-57);
     let studio=m.studio.unwrap();
     let source=if next{studio.candidate}else{studio.baseline};
     let (role,_)=contrast_summary(contrast_pairs(source,m.style));
     assert_eq!(studio.page,Page::ContrastSummaryDetail(role as u8,next));
     assert!(m.theme==CrystalLight);assert!(m.style==original);
     m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
     assert_eq!(m.studio.unwrap().page,Page::ContrastSummary);assert_eq!(m.launcher_focus,Some(focus));
    }
    click(&mut m,84,h-57);
    assert_eq!(m.studio.unwrap().page,Page::Contrast);assert_eq!(m.launcher_focus,Some(6));
   }
   assert_eq!(m.frame.windows,windows);assert!(m.style==original&&m.theme==CrystalLight);
  }
 }
 #[test]
 fn contrast_delta_shows_signed_ratio_movement_and_threshold_changes_without_apply(){
  use super::super::desktop_accessibility_extra::LARGE_LABELS;
  assert_eq!(delta_label(1168,1517),*b"UP 03.49");assert_eq!(delta_label(829,755),*b"DN 00.74");
  assert_eq!(delta_label(450,450),*b"EQ 00.00");assert_eq!(pass_change(false,true),b"GAIN");
  assert_eq!(pass_change(true,false),b"LOSS");assert_eq!(pass_change(false,false),b"SAME");
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;let original=m.style;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,155,h-211);
   for large in [false,true]{
    if large{m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);}
    click(&mut m,190,h-57);assert_eq!(m.studio.unwrap().page,Page::ContrastDelta);
    for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
     m.access=access;
     for (i,label) in [b"UP 03.49",b"UP 02.66",b"UP 00.26",b"UP 01.67",b"DN 00.74"].into_iter().enumerate(){
      let off=203-23*i as u16;
      for dy in 0..if large{21}else{14}{
       let mut expected=vec![0;w as usize];let mut actual=vec![0;w as usize];
       super::super::dock_quick::fitted_label(&mut SceneRow{y:i32::from(h-off)+dy,pixels:&mut expected},168,i32::from(h-off),96,label,large,ink);
       m.render_row(h-off+dy as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
       assert!(actual[168..264].iter().zip(&expected[168..264]).all(|(&a,&b)|(a==ink)==(b==ink)));
      }
     }
    }
    m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
    assert_eq!(m.studio.unwrap().page,Page::Contrast);assert_eq!(m.launcher_focus,Some(5));
   }
   assert_eq!(m.frame.windows,windows);assert!(m.style==original&&m.theme==CrystalLight);
  }
 }
 #[test]
 fn contrast_role_step_keeps_review_read_only_and_preserves_summary_origin(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   let theme=m.theme;let style=m.style;let windows=m.frame.windows;
   m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   click(&mut m,84,h-184);
   assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(0));
   assert!(!m.studio.unwrap().enabled(ContrastStep(true)));
   click(&mut m,185,h-57);assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(0));
   click(&mut m,290,h-57);assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(1));
   for _ in 0..3{click(&mut m,290,h-57);}
   assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(4));
   assert!(!m.studio.unwrap().enabled(ContrastStep(false)));
   click(&mut m,290,h-57);assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(4));
   click(&mut m,185,h-57);assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(3));
   click(&mut m,84,h-57);assert_eq!(m.launcher_focus,Some(3));
   click(&mut m,270,h-57);click(&mut m,296,h-57);
   assert_eq!(m.studio.unwrap().page,Page::ContrastSummaryDetail(4,true));
   click(&mut m,185,h-57);assert_eq!(m.studio.unwrap().page,Page::ContrastSummaryDetail(3,true));
   click(&mut m,84,h-57);assert_eq!(m.studio.unwrap().page,Page::ContrastSummary);
   assert_eq!(m.launcher_focus,Some(2));
   assert!((m.theme,m.style,m.frame.windows)==(theme,style,windows));
  }
 }
 #[test]
 fn contrast_renders_exact_ratios_both_sizes_and_focus_restores(){
  for (w,h) in [(640,480),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   assert_eq!(m.studio.unwrap().page,Page::Compare);
   m.control(&[b'K',0x10]).unwrap();assert_eq!(m.launcher_focus,Some(CONTRAST_INDEX));
   // Focus must leave the small new entry's first glyph row visible.
   for py in i32::from(h)-216..i32::from(h)-202{
    let mut expected=vec![0;w as usize];SceneRow{y:py,pixels:&mut expected}.text(128,i32::from(h)-216,b"RATIO",0x263550);
    let mut actual=vec![0;w as usize];m.render_row(py as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert!(actual[128..188].iter().zip(&expected[128..188]).all(|(&a,&b)|(a==0x263550)==(b==0x263550)));
   }
   m.control(b"K\n").unwrap();assert_eq!(m.studio.unwrap().page,Page::Contrast);
   for (access,masks,ink) in [(0,[0xff0000,0xff00,0xff],0x263550),(HIGH_CONTRAST,[0xff,0xff00,0xff0000],0xffffff)]{
    m.access=access;let screen_h=i32::from(h);
    for (x,y,label) in [(42,screen_h-249,b"TOKEN PAIRS ONLY".as_slice()),(42,screen_h-96,b"4.50 MIN P PASS F FAIL"),(180,screen_h-194,b"11.68P"),(266,screen_h-194,b"15.17P"),(180,screen_h-122,b"08.29P"),(266,screen_h-122,b"07.55P")]{
     for py in y..y+14{
      let mut expected=vec![0;w as usize];SceneRow{y:py,pixels:&mut expected}.text(x,y,label,ink);
      let mut actual=vec![0;w as usize];m.render_row(py as u16,&mut actual,masks,|_,_,_|Some(())).unwrap();
      let end=x as usize+label.len()*12;
      assert!(actual[x as usize..end].iter().zip(&expected[x as usize..end]).all(|(&a,&b)|(a==ink)==(b==ink)), "label {:?} at {w}x{h} row {py}",label);
     }
    }
   }
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(0));
   let mut samples=vec![0;w as usize];
   m.render_row(h-206,&mut samples,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
   assert_eq!(samples[43],0xf7f9ff);assert_eq!(samples[206],0x141e34);
   for (x,y,label) in [(42,i32::from(h)-164,b"INK 263550".as_slice()),(205,i32::from(h)-164,b"INK ECF6FF"),(42,i32::from(h)-145,b"FILL F7F9FF"),(205,i32::from(h)-145,b"FILL 141E34")]{
    for py in y..y+14{
     let mut expected=vec![0;w as usize];SceneRow{y:py,pixels:&mut expected}.text(x,y,label,0xffffff);
     let mut actual=vec![0;w as usize];m.render_row(py as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
     let end=x as usize+label.len()*12;
     assert!(actual[x as usize..end].iter().zip(&expected[x as usize..end]).all(|(&a,&b)|(a==0xffffff)==(b==0xffffff)));
    }
   }
   m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.studio.unwrap().page,Page::Contrast);assert_eq!(m.launcher_focus,Some(0));
   m.control(&[b'K',0x10]).unwrap();m.control(b"K\n").unwrap();
   assert_eq!(m.studio.unwrap().page,Page::Compare);assert_eq!(m.launcher_focus,Some(CONTRAST_INDEX));
   click(&mut m,155,h-211);assert_eq!(m.studio.unwrap().page,Page::Contrast);
   click(&mut m,84,h-57);assert_eq!(m.studio.unwrap().page,Page::Compare);
   assert_eq!(m.launcher_focus,Some(CONTRAST_INDEX));assert_eq!(m.frame.windows,windows);
  }
 }

 #[test]
 fn contrast_large_reviews_keep_complete_ratio_color_tokens_and_role_targets(){
  use super::super::desktop_accessibility_extra::LARGE_LABELS;
  for (w,h) in [(640u16,480u16),(1280,800)]{
   let mut m=fixture(w,h);let windows=m.frame.windows;let original=m.style;
   m.control(b"Ka").unwrap();click(&mut m,84,h-90);click(&mut m,84,h-57);
   m.access_tools.apply(LARGE_LABELS,&mut m.launcher_focus);
   click(&mut m,100,h-195);assert_eq!(m.studio.unwrap().page,Page::Contrast);
   let verify=|m:&mut Manager, fields:&[(usize,u16,usize,&[u8])],ink:u32|{
    for &(x,off,span,text) in fields{
     let scale=if text.len()*18<=span{3}else{2};
     let pitch=if text.len()*6*scale<=span{6*scale}else{5*scale+1};
     assert!((text.len()-1)*pitch+5*scale<=span);
     for dy in 0..21usize{
      let mut actual=vec![0;usize::from(w)];
      m.render_row(h-off+dy as u16,&mut actual,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
      for dx in 0..span{
       let cell=dx/pitch;let local=dx%pitch;
       let lit=cell<text.len()&&local<5*scale&&super::super::font::glyph(text[cell])[dy/3]&(1<<(4-local/scale))!=0;
       assert_eq!(actual[x+dx]==ink,lit,"{text:?} {w}x{h} ({dx},{dy})");
      }
     }
    }
   };
   for (access,ink) in [(0,0x263550),(HIGH_CONTRAST,0xffffff)]{
    m.access=access;
    let mut fields=vec![(42,249,120,b"TOKENS".as_slice()),(42,226,120,b"MIN 4.50"),
     (166,249,90,b"BASE"),(264,249,90,b"NEXT"),(166,226,90,b"LIGHT"),(264,226,90,b"DARK")];
    for (i,(base,next)) in [(b"11.68P",b"15.17P"),(b"10.87P",b"13.53P"),(b"09.37P",b"09.63P"),(b"10.48P",b"12.15P"),(b"08.29P",b"07.55P")].into_iter().enumerate(){
     fields.push((166,203-24*i as u16,90,base));fields.push((264,203-24*i as u16,90,next));
    }
    verify(&mut m,&fields,ink);
    // Pointer in the enlarged lower half of the Shell role: no other role.
    click(&mut m,84,h-184);assert_eq!(m.studio.unwrap().page,Page::ContrastDetail(0));
    let [a,b]=(w-8).to_le_bytes();let [c,d]=100u16.to_le_bytes();m.control(&[b'M',a,b,c,d,0]).unwrap();
    verify(&mut m,&[(42,254,70,b"ROLE"),(125,254,220,b"SHELL"),
     (42,229,145,b"LIGHT"),(205,229,145,b"DARK"),(42,164,145,b"INK 263550"),
     (205,164,145,b"INK ECF6FF"),(42,141,145,b"FILL F7F9FF"),(205,141,145,b"FILL 141E34"),
     (42,118,145,b"11.68P"),(205,118,145,b"15.17P"),
     (42,94,306,b"TOKEN 4.50 P PASS F FAIL")],ink);
    let mut pixels=vec![0;usize::from(w)];m.render_row(h-201,&mut pixels,[0xff0000,0xff00,0xff],|_,_,_|Some(())).unwrap();
    assert_eq!(pixels[43],0xf7f9ff);assert_eq!(pixels[206],0x141e34);
    m.control(b"K\t").unwrap();m.control(b"K\n").unwrap();assert_eq!(m.studio.unwrap().page,Page::Contrast);assert_eq!(m.launcher_focus,Some(0));
   }
   assert_eq!(m.frame.windows,windows);assert!(m.style==original&&m.theme==CrystalLight);
  }
 }
}

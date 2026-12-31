//! Native four-field multiline Notes page model. Physical keys are the
//! existing bounded input codes; no new keyboard or renderer authority.
use super::{save_flow::{SaveFlow,Phase,ResultState},Name,Request,BODY_LIMIT};

const CELLS:usize=22;
const UP:u8=0x10;
const DOWN:u8=0x0e;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum Screen{Edit,Tools,Preview,Waiting,Receipt,Uncertain,Verifying,Discard(bool)}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Action{Paint,Request(Request),Return}

struct Fields{bytes:[[u8;CELLS];4],len:[usize;4]}
impl Fields{
    const fn empty()->Self{Self{bytes:[[0;CELLS];4],len:[0;4]}}
    fn set(&mut self,row:usize,text:&[u8]){
        assert!(text.len()<=CELLS);
        self.bytes[row].fill(0);
        self.bytes[row][..text.len()].copy_from_slice(text);self.len[row]=text.len();
    }
    fn prefixed(&mut self,row:usize,prefix:&[u8],suffix:&[u8]){
        let mut text=[0;CELLS];let n=prefix.len()+suffix.len();assert!(n<=CELLS);
        text[..prefix.len()].copy_from_slice(prefix);text[prefix.len()..n].copy_from_slice(suffix);
        self.set(row,&text[..n]);
    }
    fn fields(&self)->[&[u8];4]{core::array::from_fn(|row|&self.bytes[row][..self.len[row]])}
}
fn two(n:usize)->[u8;2]{[b'0'+(n/10%10) as u8,b'0'+(n%10) as u8]}

pub struct Editor{
    flow:SaveFlow,screen:Screen,view_page:usize,
    message:Option<&'static [u8]>,fields:Fields,
}
impl Editor{
    pub fn open(name:Name,new:bool,bytes:&[u8])->Option<Self>{
        let mut editor=Self{flow:SaveFlow::open(name,new,bytes)?,screen:Screen::Edit,
            view_page:0,message:None,fields:Fields::empty()};
        editor.render();Some(editor)
    }
    pub fn fields(&self)->[&[u8];4]{self.fields.fields()}
    pub fn phase(&self)->Phase{self.flow.phase()}
    pub fn bytes(&self)->&[u8]{self.flow.draft().bytes()}
    fn start_review(&mut self){
        let layout=self.flow.draft().layout();
        let (row,_)=layout.locate(self.flow.draft().cursor()).expect("cursor invariant");
        self.view_page=row/2;
    }
    fn change_page(&mut self,key:u8){
        let count=self.flow.draft().layout().rows().len().div_ceil(2);
        self.view_page=if key==UP{self.view_page.saturating_sub(1)}
            else{(self.view_page+1).min(count-1)};
    }
    fn render(&mut self){
        let name=self.flow.name();
        let title=match self.screen{
            Screen::Edit=>b"EDIT ".as_slice(),Screen::Preview|Screen::Waiting=>b"SAVE ",
            Screen::Receipt=>b"SAVED ",Screen::Uncertain=>b"UNKNOWN ",Screen::Verifying=>b"VERIFY ",
            Screen::Discard(_)=>b"DISCARD ",Screen::Tools=>b"",
        };
        let draft=self.flow.draft();
        let layout=draft.layout();
        let (row,col)=layout.locate(draft.cursor()).expect("cursor invariant");
        if self.screen==Screen::Tools{
            let mut title=*b"TOOLS R00 C00";title[7..9].copy_from_slice(&two(row+1));
            title[11..13].copy_from_slice(&two(col+1));
            self.fields.set(0,&title);
            self.fields.set(1,b"L LEFT R RIGHT");
            self.fields.set(2,b"U UNDO Y REDO");
            self.fields.set(3,self.message.unwrap_or(b"UP/DN ROW TAB EDIT"));
            return;
        }
        self.fields.prefixed(0,title,name.as_bytes());
        let page=if self.screen==Screen::Edit{row/2}else{self.view_page};
        let start=(page*2).min(layout.rows().len()-1);
        for slot in 0..2{
            if let Some(span)=layout.rows().get(start+slot){
                let prefix=if self.screen==Screen::Edit&&start+slot==row{b">"}else{b" "};
                self.fields.prefixed(slot+1,prefix,&draft.bytes()[span.start as usize..span.end as usize]);
            }else{self.fields.set(slot+1,b"");}
        }
        if let Some(message)=self.message{self.fields.set(3,message);return;}
        match self.screen{
            Screen::Edit=>self.fields.set(3,b"ENT SAVE DN LF UP TOOL"),
            Screen::Preview=>{
                let mut footer=*b"ENT WRITE TAB P00/00";
                footer[15..17].copy_from_slice(&two(page+1));
                footer[18..20].copy_from_slice(&two(layout.rows().len().div_ceil(2)));
                self.fields.set(3,&footer);
            },
            Screen::Waiting=>self.fields.set(3,b"SAVING EXACT BODY"),
            Screen::Receipt=>self.fields.set(3,b"TAB BACK UP EDIT DN PG"),
            Screen::Uncertain=>self.fields.set(3,b"ENTER VERIFY TAB BACK"),
            Screen::Verifying=>self.fields.set(3,b"READING EXACT BODY"),
            Screen::Discard(false)=>self.fields.set(3,b"D DISCARD TAB KEEP"),
            Screen::Discard(true)=>self.fields.set(3,b"D DROP LOCAL TAB KEEP"),
            Screen::Tools=>unreachable!(),
        }
    }
    pub fn key(&mut self,key:u8)->Action{
        let enter=matches!(key,b'\n'|b'\r');
        self.message=None;
        let mut action=Action::Paint;
        match self.screen{
            Screen::Edit=>{
                if enter{
                    if self.flow.preview(){self.start_review();self.screen=Screen::Preview;}
                    else{self.message=Some(if self.bytes().is_empty(){b"ENTER SOME TEXT"}else{b"NO CHANGES TO SAVE"});}
                }else if key==b'\t'{
                    if self.flow.draft().dirty(){self.start_review();self.screen=Screen::Discard(false);}
                    else{action=Action::Return;}
                }else if key==UP{self.screen=Screen::Tools;}
                else if key==DOWN||matches!(key,0x20..=0x7e|8|127){
                    let draft=self.flow.edit().expect("edit screen invariant");
                    if matches!(key,8|127){draft.erase(true);}
                    else if !draft.insert(if key==DOWN{b'\n'}else{key}){
                        self.message=Some(b"40 BYTE LIMIT");
                    }
                }
            },
            Screen::Tools=>{
                if key==b'\t'{self.screen=Screen::Edit;}
                else if let Some(d)=self.flow.edit(){
                    match key{
                        b'l'|b'L'=>{let n=d.cursor().saturating_sub(1);d.place(n);},
                        b'r'|b'R'=>{let n=(d.cursor()+1).min(d.bytes().len());d.place(n);},
                        b'u'|b'U'=>{if !d.undo(){self.message=Some(b"NO EDIT TO UNDO");}},
                        b'y'|b'Y'=>{if !d.redo(){self.message=Some(b"NO EDIT TO REDO");}},
                        UP=>{d.vertical(-1);},DOWN=>{d.vertical(1);},_=>{},
                    }
                }
            },
            Screen::Preview=>{
                if enter{
                    if let Some(request)=self.flow.confirm(key){self.screen=Screen::Waiting;action=Action::Request(request);}
                }else if key==b'\t'{self.flow.cancel_preview();self.screen=Screen::Edit;}
                else if matches!(key,UP|DOWN){self.change_page(key);}
            },
            Screen::Waiting|Screen::Verifying=>{},
            Screen::Receipt=>{
                if key==b'\t'{action=Action::Return;}
                else if key==UP{self.flow.edit();self.screen=Screen::Edit;}
                else if key==DOWN{
                    let pages=self.flow.draft().layout().rows().len().div_ceil(2);
                    self.view_page=(self.view_page+1)%pages;
                }
            },
            Screen::Uncertain=>{
                if enter{
                    if let Some(request)=self.flow.begin_verify(key){self.screen=Screen::Verifying;action=Action::Request(request);}
                }else if key==b'\t'{self.screen=Screen::Discard(true);}
            },
            Screen::Discard(uncertain)=>{
                if matches!(key,b'd'|b'D'){action=Action::Return;}
                else if key==b'\t'{self.screen=if uncertain{Screen::Uncertain}else{Screen::Edit};}
                else if matches!(key,UP|DOWN){self.change_page(key);}
            },
        }
        self.render();action
    }
    pub fn reply(&mut self,wire:&[u8])->bool{
        let outcome=match self.screen{
            Screen::Waiting=>self.flow.receipt(wire),
            Screen::Verifying=>self.flow.verified(wire),
            _=>return false,
        };
        self.message=None;
        match outcome{
            ResultState::Committed|ResultState::VerifiedExact=>{
                self.screen=Screen::Receipt;self.view_page=0;
                if outcome==ResultState::VerifiedExact{self.message=Some(b"EXACT MATCH TAB BACK");}
            },
            ResultState::Failed=>{self.screen=Screen::Edit;self.message=Some(b"NOT SAVED DRAFT KEPT");},
            ResultState::Uncertain=>{self.screen=Screen::Uncertain;},
            ResultState::Ignored=>return false,
        }
        self.render();
        matches!(outcome,ResultState::Committed|ResultState::VerifiedExact)
    }
}
const _:()=assert!(BODY_LIMIT==40);

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{Body,ReadReply,receipt::MutationReceipt};
    fn name()->Name{Name::parse(b"draft").unwrap()}
    #[test]
    fn actual_four_fields_and_physical_keys_share_exact_multiline_draft(){
        let mut e=Editor::open(name(),true,b"").unwrap();
        assert_eq!(e.fields()[0],b"EDIT draft");
        assert_eq!(e.fields()[3],b"ENT SAVE DN LF UP TOOL");
        for &b in b"first"{assert_eq!(e.key(b),Action::Paint);}
        e.key(DOWN);
        for &b in b"second  "{assert_eq!(e.key(b),Action::Paint);}
        assert_eq!(e.bytes(),b"first\nsecond  ");
        assert_eq!(e.fields()[1],b" first");
        assert_eq!(e.fields()[2],b">second  ");
        assert_eq!(e.key(UP),Action::Paint);assert_eq!(e.fields()[0],b"TOOLS R02 C09");
        e.key(b'l');e.key(b'\t');assert_eq!(e.key(b'!'),Action::Paint);
        assert_eq!(e.bytes(),b"first\nsecond ! ");
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.fields()[0],b"SAVE draft");
        assert_eq!(e.fields()[3],b"ENT WRITE TAB P01/01");
        assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.phase(),Phase::Editing);
        assert_eq!(e.key(b'\n'),Action::Paint);
        let Action::Request(request)=e.key(b'\n')else{panic!("no explicit save")};
        assert_eq!(request,Request::Create(name(),Body::parse(e.bytes()).unwrap()));
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert!(e.reply(&MutationReceipt::new(request,true).unwrap().encode()));
        assert_eq!(e.fields()[0],b"SAVED draft");
        assert_eq!(e.key(b'\t'),Action::Return);
    }
    #[test]
    fn failed_and_uncertain_save_keep_exact_draft_and_require_recovery_input(){
        let mut e=Editor::open(name(),true,b"").unwrap();
        e.key(b'a');e.key(DOWN);e.key(b'b');
        e.key(b'\n');let Action::Request(request)=e.key(b'\n')else{panic!()};
        assert!(!e.reply(&MutationReceipt::new(request,false).unwrap().encode()));
        assert_eq!(e.fields()[3],b"NOT SAVED DRAFT KEPT");
        e.key(b'\n');assert!(matches!(e.key(b'\n'),Action::Request(_)));
        assert!(!e.reply(b"E"));assert_eq!(e.phase(),Phase::Uncertain);
        e.key(b'c');assert_eq!(e.bytes(),b"a\nb");
        assert_eq!(e.key(b'\t'),Action::Paint);assert_eq!(e.fields()[3],b"D DROP LOCAL TAB KEEP");
        e.key(b'\t');assert_eq!(e.key(b'\n'),Action::Request(Request::Read(name())));
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert!(e.reply(&ReadReply::Text(Body::parse(b"a\nb").unwrap()).encode()));
        assert_eq!(e.fields()[3],b"EXACT MATCH TAB BACK");
    }
    #[test]
    fn preview_pages_show_every_hard_break_and_discard_is_explicit(){
        let mut e=Editor::open(name(),true,b"").unwrap();
        for _ in 0..40{assert_eq!(e.key(DOWN),Action::Paint);}
        assert_eq!(e.bytes(),&[b'\n';40]);
        e.key(b'x');assert_eq!(e.fields()[3],b"40 BYTE LIMIT");
        e.key(b'\n');assert_eq!(e.fields()[3],b"ENT WRITE TAB P21/21");
        for _ in 0..21{e.key(UP);}
        assert_eq!(e.fields()[3],b"ENT WRITE TAB P01/21");
        assert_eq!(e.key(b'\t'),Action::Paint);
        assert_eq!(e.key(b'\t'),Action::Paint);
        assert_eq!(e.fields()[3],b"D DISCARD TAB KEEP");
        assert_eq!(e.key(b'\n'),Action::Paint);
        assert_eq!(e.key(b'd'),Action::Return);
    }
}

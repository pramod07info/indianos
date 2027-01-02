#[path="../src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;
#[path="../src/ui/terminal/terminal_line.rs"]
mod terminal_line;
use terminal_line::{Action,Line,MAX_NOTE};
#[test]fn integrity_loss_poison_survives_focus_loss_and_rejects_truncated_commands(){
 for front in [1,2]{
  let mut line=Line::new();
  for &byte in b"write secret"{line.feed(byte);}
  // Ordinary keys are focus-gated, but the broker forwards transport loss
  // independently, even while this editor is suspended in Files.
  assert_eq!(terminal_line::accepts_input(front,true,b'x'),front==2);
  assert_eq!(line.feed(0),Action::Invalid);
  for &byte in b"write injected"{line.feed(byte);}
  assert_eq!(line.feed(b'\n'),Action::Invalid);
  for &byte in b"write recovered"{line.feed(byte);}
  let Action::Write{bytes,len}=line.feed(b'\n')else{panic!("failed to recover after loss")};
  assert_eq!(&bytes[..len],b"recovered");
 }
}
fn enter(line:&mut Line,bytes:&[u8])->Action{
 for &byte in bytes{line.feed(byte);}line.feed(b'\n')
}
#[test]fn suspended_editor_cannot_capture_another_windows_physical_keys(){
 let mut line=Line::new();
 assert!(!terminal_line::accepts_input(1,false,b'\n'));
 assert!(terminal_line::accepts_input(2,false,b'\n'));
 assert!(!terminal_line::accepts_input(2,false,b'z'));
 for &byte in b"write kept"{
  assert!(terminal_line::accepts_input(2,true,byte));line.feed(byte);
 }
 // Physical focus switches to Files while the editor remains open. No key,
 // including Enter/Tab/backspace, reaches the suspended Terminal parser.
 for front in [0,1,3,u32::MAX]{
  for byte in [b'z',b'\n',b'\t',8]{
   assert!(!terminal_line::accepts_input(front,true,byte));
  }
 }
 assert!(terminal_line::accepts_input(2,true,b'\n'));
 let Action::Write{bytes,len}=line.feed(b'\n')else{panic!("lost suspended line")};
 assert_eq!(&bytes[..len],b"kept");
}
#[test]fn named_file_commands_roundtrip_without_changing_legacy_commands(){
 use terminal_fs::{Command,Name};
 let name=Name::parse(b"note").unwrap();
 let other=Name::parse(b"saved").unwrap();
 for (text,expected) in [(b"touch note".as_slice(),Command::Touch(name)),
   (b"cat note",Command::Read(name)),(b"rm note",Command::Remove(name)),
   (b"mkdir note",Command::Mkdir(name)),
   (b"mv note saved",Command::Move{from:name,to:other})]{
  let mut line=Line::new();
  assert_eq!(enter(&mut line,text),Action::Filesystem(expected));
  let mut wire=[0xff;64];
  assert_eq!(terminal_fs::encode(expected,&mut wire),Some(64));
  assert_eq!(terminal_fs::decode(&wire),Some(expected));
 }
 let mut line=Line::new();
 assert!(matches!(enter(&mut line,b"write note=unchanged  "),Action::Write{len:16,..}));
 assert_eq!(enter(&mut line,b"cat"),Action::Read);
}
#[test]fn named_put_preserves_equals_and_trailing_spaces_and_rejects_invalid_payload(){
 use terminal_fs::Command;
 let mut line=Line::new();
 let Action::Filesystem(command)=enter(&mut line,b"put note=a=b  ")else{panic!("put rejected")};
 let Command::Put{bytes,len,..}=command else{panic!("wrong action")};
 assert_eq!(&bytes[..len as usize],b"a=b  ");
 let mut wire=[0;64];assert_eq!(terminal_fs::encode(command,&mut wire),Some(64));
 assert_eq!(terminal_fs::decode(&wire),Some(command));
 for text in [b"put note=".as_slice(),b"put note=x\n",b"put note=\x7f",
   b"put note=123456789012345678901",b"put =x",b"put ../key=x"]{
  assert_eq!(terminal_fs::parse(text),None);
 }
}
#[test]fn filename_validation_cannot_escape_the_shared_single_component(){
 use terminal_fs::Name;
 for candidate in [b"".as_slice(),b".",b"..",b"../key",b"a/b",b"/boot",
   b"a b",b"a\0b",b"a;b",b"abcdefghijklmnop"]{
  assert!(Name::parse(candidate).is_none(),"{candidate:?}");
 }
 for byte in 0..=255u8{
  let valid=byte.is_ascii_alphanumeric()||matches!(byte,b'_'|b'-');
  assert_eq!(Name::parse(&[byte]).is_some(),valid,"{byte}");
 }
 let name=Name::parse(b"abcdefghijklmn-").unwrap();
 let mut path=[0xff;24];assert_eq!(name.path(&mut path),23);
 assert_eq!(&path,b"/shared/abcdefghijklmn-\0");
 let name=Name::parse(b"a.b").unwrap();
 assert_eq!(name.path(&mut path),11);assert_eq!(&path[..11],b"/shared/a.b");
 assert_eq!(&path[11..],&[0;13]);
}
#[test]fn broker_rejects_malformed_wire_lengths_padding_and_unknown_operations(){
 let command=terminal_fs::parse(b"mv note saved").unwrap();
 let mut valid=[0;64];terminal_fs::encode(command,&mut valid).unwrap();
 for length in 0..64{assert_eq!(terminal_fs::decode(&valid[..length]),None);}
 let mut oversized=valid.to_vec();oversized.push(0);assert_eq!(terminal_fs::decode(&oversized),None);
 for index in (5..8).chain(12..23).chain(28..64){
  let mut bad=valid;bad[index]=1;
  assert_eq!(terminal_fs::decode(&bad),None,"padding {index}");
 }
 for (index,expected) in [(2,4),(3,5),(4,0)]{
  for value in 0..=255u8{
   let mut bad=valid;bad[index]=value;
   assert_eq!(terminal_fs::decode(&bad).is_some(),value==expected,"field {index}={value}");
  }
 }
 for opcode in [0,1,2,3,4,6,7,255]{
  let mut bad=valid;bad[1]=opcode;assert_eq!(terminal_fs::decode(&bad),None);
 }
 for index in [0,8,9,23,24]{
  let mut bad=valid;bad[index]=b'/';assert_eq!(terminal_fs::decode(&bad),None);
 }
}
#[test]fn broker_rechecks_put_bytes_even_when_a_client_bypasses_editor_parse(){
 use terminal_fs::{Command,Name};
 let command=terminal_fs::parse(b"put note=hello").unwrap();
 let mut wire=[0;64];terminal_fs::encode(command,&mut wire).unwrap();
 for byte in (0..=255u8).filter(|byte|!(0x20..=0x7e).contains(byte)){
  let mut bad=wire;bad[40]=byte;assert_eq!(terminal_fs::decode(&bad),None);
 }
 let name=Name::parse(b"note").unwrap();
 for len in [0,21,255]{
  let invalid=Command::Put{name,bytes:[b'x';20],len};
  let mut output=[0xff;64];assert_eq!(terminal_fs::encode(invalid,&mut output),None);
  assert_eq!(output,[0;64]);
 }
}
#[test]fn named_commands_do_not_recover_from_editor_overflow_or_control_loss(){
 let mut line=Line::new();
 for _ in 0..33{line.feed(b'x');}
 for _ in 0..33{line.feed(8);}
 assert_eq!(enter(&mut line,b"rm note"),Action::Invalid);
 assert!(matches!(enter(&mut line,b"touch note"),Action::Filesystem(_)));
 line.feed(0);assert_eq!(enter(&mut line,b"put note=forged"),Action::Invalid);
 assert!(matches!(enter(&mut line,b"put note=valid"),Action::Filesystem(_)));
 let mut long=b"put abcdefghijklmno=".to_vec();long.extend_from_slice(&[b'x';20]);
 assert_eq!(enter(&mut line,&long),Action::Invalid);
}
#[test]fn invalid_transport_bytes_poison_the_whole_command_until_delimiter(){
 for byte in (0..=255u8).filter(|b|!matches!(b,8|9|10|13|32..=127)){
  let mut line=Line::new();
  for &b in b"write pre"{line.feed(b);}
  assert_eq!(line.feed(byte),Action::Invalid);
  for &b in b"\x08write forged"{line.feed(b);}
  assert_eq!(line.feed(b'\n'),Action::Invalid);
  assert_eq!(enter(&mut line,b"cat"),Action::Read);
 }
 let mut line=Line::new();line.feed(0);
 assert_eq!(line.feed(b'\t'),Action::Leave);
 assert_eq!(enter(&mut line,b"ls"),Action::List);
}
#[test]fn editing_preserves_literal_payload_and_resets_after_submit(){
 let mut line=Line::new();
 assert_eq!(enter(&mut line,b"write note  "),Action::Write{
  bytes:*b"note  \0\0\0\0\0\0\0\0\0\0\0\0\0\0",len:6});
 assert_eq!(enter(&mut line,b"cat"),Action::Read);
 for &b in b"write NOTX"{line.feed(b);}
 line.feed(8);line.feed(b'E');
 let mut expected=[0;MAX_NOTE];expected[..4].copy_from_slice(b"NOTE");
 assert_eq!(line.feed(b'\n'),Action::Write{bytes:expected,len:4});
}
#[test]fn oversized_input_never_executes_a_truncated_command(){
 let mut line=Line::new();
 for &b in b"write "{line.feed(b);}
 for _ in 0..80{line.feed(b'X');}
 for _ in 0..40{line.feed(8);}
 assert_eq!(line.feed(b'\n'),Action::Invalid);
 assert_eq!(enter(&mut line,b"cat"),Action::Read);
}
#[test]fn unknown_private_paths_empty_and_long_writes_are_rejected(){
 let mut line=Line::new();
 for candidate in [b"".as_slice(),b"write ",
  b"rm /shared/readme",b"cat /etc/secret",b"write 123456789012345678901"]{
  assert_eq!(enter(&mut line,candidate),Action::Invalid);
 }
 assert_eq!(line.feed(b'\t'),Action::Leave);
 assert_eq!(enter(&mut line,b"cat"),Action::Read);
}
#[test]fn display_is_bounded_and_backspace_never_underflows(){
 let mut line=Line::new();line.feed(8);
 let mut out=[0;22];assert_eq!(line.display(&mut out),2);
 for &b in b"write 12345678901234567890"{line.feed(b);}
 assert_eq!(line.display(&mut out),22);
 assert_eq!(&out,b"> 12345678901234567890");
 line.feed(b'\t');assert_eq!(line.display(&mut out),2);
}
#[test]fn directory_and_stat_commands_have_no_client_selected_paths(){
 let mut line=Line::new();
 assert_eq!(enter(&mut line,b"ls"),Action::List);
 assert_eq!(enter(&mut line,b"stat"),Action::Stat);
 for candidate in [b"ls /".as_slice(),b"ls /etc",b"stat /etc/secret",b"stat ",b"ls;cat"]{
  assert_eq!(enter(&mut line,candidate),Action::Invalid);
 }
}
#[test]fn directory_rendering_rejects_truncation_and_controls_without_partial_output(){
 use terminal_line::directory_text;
 let mut out=[0xff;MAX_NOTE];
 assert_eq!(directory_text(b"f:readme\n",&mut out),Some(8));
 assert_eq!(&out[..8],b"f:readme");
 assert_eq!(directory_text(b"d:a\nf:b\n",&mut out),Some(7));
 assert_eq!(&out[..7],b"d:a f:b");
 assert_eq!(directory_text(b"",&mut out),Some(0));
 for bad in [b"f:readme".as_slice(),b"f:a\x1b\n",b"f:a\r\n",b"f:abcdefghijklmnopqrs\n"]{
  assert_eq!(directory_text(bad,&mut out),None);
  assert_eq!(out,[0;MAX_NOTE]);
 }
}
#[test]fn positioned_patch_is_canonical_bounded_and_preserves_exact_payload(){
 use terminal_fs::Command;
 for (text,offset,expected) in [(b"patch peer 2=xy".as_slice(),2,b"xy".as_slice()),
   (b"patch peer 0=a=b  ",0,b"a=b  "),(b"patch peer 19=x",19,b"x")]{
  let mut line=Line::new();
  let Action::Filesystem(command)=enter(&mut line,text)else{panic!("patch rejected")};
  let Command::Patch{offset:actual,bytes,len,..}=command else{panic!("wrong operation")};
  assert_eq!(actual,offset);assert_eq!(&bytes[..len as usize],expected);
  let mut wire=[0xff;64];assert_eq!(terminal_fs::encode(command,&mut wire),Some(64));
  assert_eq!(wire[1],7);assert_eq!(u16::from_le_bytes([wire[5],wire[6]]),offset);
  assert_eq!(terminal_fs::decode(&wire),Some(command));
 }
 for invalid in [b"patch peer 20=x".as_slice(),b"patch peer 19=xx",b"patch peer 2=",
   b"patch peer -1=x",b"patch peer 01=x",b"patch peer 65535=x",b"patch peer =x",
   b"patch peer x=x",b"patch peer 2=\n",b"patch ../key 2=x",b"patch peer  2=x"]{
  assert_eq!(terminal_fs::parse(invalid),None,"{invalid:?}");
 }
}
#[test]fn positioned_patch_broker_rechecks_offset_padding_and_payload(){
 let command=terminal_fs::parse(b"patch peer 2=xy").unwrap();
 let mut wire=[0;64];terminal_fs::encode(command,&mut wire).unwrap();
 for index in [3,6,7,12,23,40,57,58,63]{
  let mut bad=wire;bad[index]=255;assert_eq!(terminal_fs::decode(&bad),None,"byte {index}");
 }
 for offset in 0..=255u8{
  let mut input=wire;input[5]=offset;
  assert_eq!(terminal_fs::decode(&input).is_some(),offset<=18);
 }
 for byte in (0..=255u8).filter(|b|!(0x20..=0x7e).contains(b)){
  let mut bad=wire;bad[38]=byte;assert_eq!(terminal_fs::decode(&bad),None);
 }
 for (offset,len) in [(20,1),(u16::MAX,1),(0,0),(0,21),(0,255)]{
  let terminal_fs::Command::Patch{name,..}=command else{unreachable!()};
  let bad=terminal_fs::Command::Patch{name,offset,bytes:[b'x';20],len};
  let mut out=[255;64];assert_eq!(terminal_fs::encode(bad,&mut out),None);assert_eq!(out,[0;64]);
 }
 // Offset bytes remain reserved for every older operation.
 for command in [b"put peer=xy".as_slice(),b"touch peer",b"mv peer other"]{
  let mut old=[0;64];terminal_fs::encode(terminal_fs::parse(command).unwrap(),&mut old).unwrap();
  old[5]=1;assert_eq!(terminal_fs::decode(&old),None);
 }
}

#[test]fn direct_edit_is_a_separate_bounded_non_broker_action(){
 use terminal_fs::Command;
 let mut line=Line::new();
 let Action::Delegated(Command::Patch{name,offset,bytes,len})=enter(&mut line,b"edit note 1=x")
  else{panic!("valid direct edit not recognized")};
 assert_eq!((name.as_bytes(),offset,&bytes[..usize::from(len)]),(b"note".as_slice(),1,b"x".as_slice()));
 for text in [b"edit ../n 0=x".as_slice(),b"edit a/b 1=x",b"edit longer 1=x",b"edit n 01=x",b"edit n 0="]{
  assert_eq!(enter(&mut line,text),Action::Invalid);
 }
 assert!(matches!(enter(&mut line,b"patch note 1=x"),Action::Filesystem(Command::Patch{..})));
}

fn desk_enter(editor:&mut terminal_line::DeskEditor,text:&[u8])->Action{
 for &key in text{editor.feed(key);}editor.feed(b'\n')
}
fn response(editor:&mut terminal_line::DeskEditor,text:&[u8],expected:&[u8]){
 let Action::Local(reply)=desk_enter(editor,text)else{panic!("expected local reply")};
 assert_eq!(reply.bytes(),expected);
}
fn desk_display(editor:&terminal_line::DeskEditor,expected:&[u8]){
 let mut out=[0;22];
 let n=editor.display(&mut out);assert_eq!(&out[..n],expected);
}

#[test]
fn desktop_history_recall_filters_by_draft_without_dispatching_and_restores_it(){
 let mut e=terminal_line::DeskEditor::new();
 assert_eq!(desk_enter(&mut e,b"cat"),Action::Read);
 assert_eq!(desk_enter(&mut e,b"ls"),Action::List);
 assert!(matches!(desk_enter(&mut e,b"cat readme"),Action::Filesystem(terminal_fs::Command::Read(_))));
 for &b in b"ca"{e.feed(b);}
 assert_eq!(e.feed(0x10),Action::Changed);desk_display(&e,b"> cat readme");
 assert_eq!(e.feed(0x10),Action::Changed);desk_display(&e,b"> cat");
 assert_eq!(e.feed(0x0e),Action::Changed);desk_display(&e,b"> cat readme");
 assert_eq!(e.feed(0x0e),Action::Changed);desk_display(&e,b"> ca");
 e.clear();e.feed(0x10);e.feed(8);e.feed(0x0e);desk_display(&e,b"> cat readm");
 assert_eq!(e.feed(b'\t'),Action::Leave);desk_display(&e,b"> ");
 response(&mut e,b"history last",b"cat readme");
}

#[test]
fn desktop_history_is_session_only_bounded_and_never_retains_write_payloads(){
 let mut e=terminal_line::DeskEditor::new();
 response(&mut e,b"history",b"READ HISTORY: 0");
 assert!(matches!(desk_enter(&mut e,b"write private"),Action::Write{..}));
 assert!(matches!(desk_enter(&mut e,b"put n=secret"),Action::Filesystem(terminal_fs::Command::Put{..})));
 assert!(matches!(desk_enter(&mut e,b"edit n 0=x"),Action::Delegated(_)));
 response(&mut e,b"history last",b"NO READ HISTORY");
 for &letter in b"abcdefg"{
  let input=[b'c',b'a',b't',b' ',letter];
  assert!(matches!(desk_enter(&mut e,&input),Action::Filesystem(terminal_fs::Command::Read(_))));
 }
 desk_enter(&mut e,b"cat g");
 response(&mut e,b"history",b"READ HISTORY: 6");
 for _ in 0..9{e.feed(0x10);}
 desk_display(&e,b"> cat b");
 e.clear();
 response(&mut e,b"history clear",b"HISTORY CLEARED");
 response(&mut e,b"history last",b"NO READ HISTORY");
 let Action::Local(reply)=e.feed(0x10)else{panic!("empty history")};
 assert_eq!(reply.bytes(),b"NO READ HISTORY");
}

#[test]
fn desktop_review_local_tools_and_help_cannot_dispatch_storage_operations(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"review cat".as_slice(),b"SYNTAX OK: READ".as_slice()),
  (b"review write safe",b"SYNTAX OK: WRITE"),
  (b"review put test=x",b"SYNTAX OK: WRITE"),
  (b"review rm test",b"SYNTAX OK: CHANGE PATH"),
  (b"review mkdir test",b"SYNTAX OK: CREATE"),
  (b"review edit n 0=x",b"SYNTAX OK: SCOPED EDIT"),
  (b"review cat ../etc",b"INVALID SYNTAX"),
  (b"help",b"HELP KEYS READ GUIDE"),
  (b"help keys",b"UP DOWN HIST TAB EXIT"),
  (b"help read",b"CAT LS STAT CAT NAME"),
  (b"help files",b"TOUCH MKDIR MV RM"),
  (b"help write",b"WRITE TEXT PUT NAME=X"),
  (b"help edit",b"PATCH OR EDIT N 0=X"),
  (b"help history",b"HISTORY LAST CLEAR"),
  (b"help review",b"REVIEW CMD NO IO"),
  (b"help limits",b"32 INPUT 20 NOTE BYTES"),
  (b"help local",b"PWD ECHO CLEAR"),
  (b"pwd",b"/SHARED"),(b"echo hello  ",b"hello  "),
  (b"echo 123456789012345678901",b"ECHO LIMIT 20 BYTES"),
  (b"clear",b" "),(b"",b"> "),(b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn desktop_history_does_not_recover_lost_or_overflowed_input(){
 let mut e=terminal_line::DeskEditor::new();
 assert_eq!(desk_enter(&mut e,b"cat"),Action::Read);
 assert_eq!(e.feed(0),Action::Invalid);
 assert_eq!(e.feed(0x10),Action::Invalid);
 assert_eq!(desk_enter(&mut e,b"write ignored"),Action::Invalid);
 for _ in 0..33{e.feed(b'x');}
 assert_eq!(e.feed(0x10),Action::Invalid);
 assert_eq!(e.feed(b'\n'),Action::Invalid);
 assert_eq!(e.feed(0x10),Action::Changed);
 desk_display(&e,b"> cat");
}

#[test]
fn desktop_read_history_queries_page_without_reexecuting_and_drop_only_latest(){
 let mut e=terminal_line::DeskEditor::new();
 assert_eq!(desk_enter(&mut e,b"cat"),Action::Read);
 assert_eq!(desk_enter(&mut e,b"stat"),Action::Stat);
 assert_eq!(desk_enter(&mut e,b"ls"),Action::List);
 response(&mut e,b"history first",b"cat");
 response(&mut e,b"history 2",b"stat");
 response(&mut e,b"history 6",b"NO SUCH HISTORY ENTRY");
 response(&mut e,b"history find AT",b"stat");
 response(&mut e,b"history matches",b"HISTORY MATCHES 2");
 response(&mut e,b"history next",b"cat");
 response(&mut e,b"history next",b"NO OLDER MATCH");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 response(&mut e,b"history last",b"stat");
 e.feed(b'C');e.feed(b'A');assert_eq!(e.feed(0x10),Action::Changed);desk_display(&e,b"> cat");
 e.clear();
 response(&mut e,b"history clear",b"HISTORY CLEARED");
 response(&mut e,b"history matches",b"NO HISTORY QUERY");
}

#[test]
fn desktop_drafts_are_explicit_bounded_local_and_load_without_dispatch(){
 let mut e=terminal_line::DeskEditor::new();
 response(&mut e,b"help draft",b"DRAFT SAVE SHOW LOAD");
 response(&mut e,b"draft save  cat ",b"DRAFT SAVED");
 response(&mut e,b"draft size",b"DRAFT BYTES 05");
 response(&mut e,b"draft trim",b"DRAFT UPDATED");
 response(&mut e,b"draft check",b"SYNTAX OK: READ");
 response(&mut e,b"draft upper",b"DRAFT UPDATED");
 response(&mut e,b"draft show",b"CAT");
 response(&mut e,b"draft lower",b"DRAFT UPDATED");
 response(&mut e,b"draft append  readme",b"DRAFT APPENDED");
 response(&mut e,b"draft show",b"cat readme");
 response(&mut e,b"draft undo",b"DRAFT CHANGE UNDONE");
 response(&mut e,b"draft show",b"cat");
 response(&mut e,b"draft redo",b"DRAFT CHANGE REDONE");
 assert_eq!(desk_enter(&mut e,b"draft load"),Action::Changed);
 desk_display(&e,b"> cat readme");
 e.clear();
 response(&mut e,b"draft append  012345678901",b"DRAFT LIMIT 20 BYTES");
 response(&mut e,b"draft show",b"cat readme");
 response(&mut e,b"draft clear",b"DRAFT CLEARED");
 response(&mut e,b"draft show",b"NO SAVED DRAFT");
 response(&mut e,b"history",b"READ HISTORY: 0");
}


#[test]
fn command_guide_search_is_bounded_and_navigation_never_dispatches(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help guide".as_slice(),b"GUIDE ALL FIND COUNT".as_slice()),
  (b"guide show",b"NO GUIDE MATCH"),
  (b"guide all",b"cat"),(b"guide count",b"GUIDE MATCHES 12"),
  (b"guide find READ",b"cat"),(b"guide count",b"GUIDE MATCHES 2"),
  (b"guide back",b"FIRST GUIDE MATCH"),(b"guide next",b"cat readme"),
  (b"guide next",b"LAST GUIDE MATCH"),(b"guide show",b"cat readme"),
  (b"guide why",b"READ A NAMED FILE"),(b"guide back",b"cat"),
  (b"guide find zzzz",b"NO GUIDE MATCH"),(b"guide count",b"GUIDE MATCHES 0"),
  (b"guide next",b"NO GUIDE MATCH"),(b"guide why",b"NO GUIDE MATCH"),
  (b"guide find    ",b"GUIDE FIND NEEDS TEXT"),(b"guide load",b"NO GUIDE MATCH"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn command_guide_stages_reads_but_never_stages_mutations(){
 let mut e=terminal_line::DeskEditor::new();
 response(&mut e,b"guide find remove",b"rm note");
 response(&mut e,b"guide load",b"READ EXAMPLES ONLY");
 desk_display(&e,b"> ");
 response(&mut e,b"guide find list",b"ls");
 response(&mut e,b"guide why",b"LIST SHARED FILES");
 assert_eq!(desk_enter(&mut e,b"guide load"),Action::Changed);
 desk_display(&e,b"> ls");
 assert_eq!(e.feed(b'\t'),Action::Leave);
 response(&mut e,b"history",b"READ HISTORY: 0");
 assert_eq!(desk_enter(&mut e,b"guide load"),Action::Changed);
 assert_eq!(e.feed(b'\n'),Action::List);
 response(&mut e,b"history",b"READ HISTORY: 1");
 let mut fresh=terminal_line::DeskEditor::new();
 response(&mut fresh,b"guide load",b"NO GUIDE MATCH");
}

#[test]
fn command_guide_cannot_salvage_lost_or_overflowed_editor_input(){
 let mut e=terminal_line::DeskEditor::new();
 response(&mut e,b"guide find list",b"ls");
 assert_eq!(e.feed(0),Action::Invalid);
 assert_eq!(desk_enter(&mut e,b"guide load"),Action::Invalid);
 for &byte in b"guide load123456789012345678901234567890123"{e.feed(byte);}
 assert_eq!(e.feed(b'\n'),Action::Invalid);
 assert_eq!(desk_enter(&mut e,b"guide load"),Action::Changed);
 desk_display(&e,b"> ls");
}

#[path="../src/ui/notes/desktop_notes.rs"]
mod desktop_notes;

#[test]
fn graphical_notes_create_and_open_use_distinct_bounded_requests() {
    use desktop_notes::{Action as N, Notes};
    let mut editor = terminal_line::DeskEditor::new();
    let Action::Local(hint) = desk_enter(&mut editor, b"help notes") else {
        panic!("Notes help must stay in Terminal");
    };
    assert_eq!(hint.bytes(), b"TYPE NOTES FOR EDITOR");
    assert_eq!(desk_enter(&mut editor, b"notes"), Action::Notes);
    let mut form = Notes::new();
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'n'), N::Paint);
    for &k in b"daily" { assert_eq!(form.key(k), N::Paint); }
    assert_eq!(form.key(b'\n'), N::Paint); // Moves to the body; no I/O.
    for &k in b"hello" { assert_eq!(form.key(k), N::Paint); }
    let N::Submit(cmd @ terminal_fs::Command::CreateNote { len: 5, .. }) = form.key(b'\n') else {
        panic!("Save must create a new note without overwrite");
    };
    let mut wire = [0; terminal_fs::WIRE_BYTES];
    assert_eq!(terminal_fs::encode(cmd, &mut wire), Some(wire.len()));
    assert_eq!(terminal_fs::decode(&wire), Some(cmd));
    assert_eq!(form.key(b'\n'), N::Paint); // Pending is not a second dispatch.
    form.reply(b"E");
    assert_eq!(form.fields()[1], b"hello");
    assert_eq!(form.fields()[3], b"NOT SAVED DRAFT KEPT");
    assert_eq!(form.key(b'\n'), N::Submit(cmd)); // Only an explicit new submission.
    form.reply(b"O");
    assert_eq!(form.fields()[3], b"SAVED V VERIFY");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'o'), N::Paint);
    for &k in b"daily" { assert_eq!(form.key(k), N::Paint); }
    assert!(matches!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(_))));
    form.reply(b"Dhello");
    assert_eq!(form.fields()[1], b"hello");
    assert_eq!(form.key(b'!'), N::Paint);
    assert!(matches!(form.key(b'\n'), N::Submit(terminal_fs::Command::Put { len: 6, .. })));
}

#[test]
fn graphical_notes_never_truncate_names_or_save_across_input_loss() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'n');
    for &k in b"first/second" { assert_eq!(form.key(k), N::Paint); }
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[0], b"NEW NOTE NAME");
    assert_eq!(form.fields()[3], b"INVALID USE BACKSPACE");
    form.key(8);
    assert_eq!(form.key(b'\n'), N::Paint);
    for _ in 0..21 { form.key(b'a'); }
    assert_eq!(form.key(b'\n'), N::Paint); // Never save the first 20 silently.
    assert_eq!(form.fields()[3], b"MAX 20 USE BACKSPACE");
    assert_eq!(form.key(0), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES PAUSED");
    assert_eq!(form.fields()[1], b"DRAFT DISCARDED");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    assert_eq!(form.key(b'\t'), N::Close);
}

#[test]
fn graphical_notes_create_wire_distinguishes_create_from_replace_and_rejects_long_names() {
    let name = terminal_fs::Name::parse(b"12345678901234").unwrap();
    let mut out = [0; 64];
    let data = [b'x'; 20];
    assert_eq!(terminal_fs::encode(terminal_fs::Command::CreateNote { name, bytes: data, len: 1 }, &mut out), None);
    assert_eq!(terminal_fs::encode(terminal_fs::Command::Put { name, bytes: data, len: 1 }, &mut out), Some(64));
    out[1] = 8; // Forged create does not inherit the Put path limit.
    assert_eq!(terminal_fs::decode(&out), None);
}

#[test]
fn notes_require_explicit_discard_and_enter_never_submits_from_the_dialog() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'n');
    for &k in b"daily" { form.key(k); }
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"DISCARD THIS DRAFT");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[1], b"daily");
    form.key(b'\n');
    for &k in b"work" { form.key(k); }
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"work");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'd'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    assert_eq!(form.fields()[3], b"DRAFT DISCARDED");
    assert_eq!(form.key(b'\t'), N::Close);
}

#[test]
fn unchanged_opened_note_and_restored_draft_never_emit_a_write() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'o');
    for &k in b"daily" { form.key(k); }
    assert!(matches!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(_))));
    form.reply(b"Done");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[3], b"NO CHANGES TO SAVE");
    form.key(b'!');
    assert_eq!(form.key(0x0e), N::Paint);
    assert_eq!(form.fields()[0], b"SAVED TEXT PREVIEW");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[1], b"one!");
    form.key(0x0e);
    assert_eq!(form.key(b'r'), N::Paint);
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Close);
}

#[test]
fn input_loss_cancels_both_notes_dialogs_without_submitting_or_resuming() {
    use desktop_notes::{Action as N, Notes};
    for confirmation in [b'\t', 0x0e] {
        let mut form = Notes::new();
        form.key(b'o');
        for &k in b"daily" { form.key(k); }
        form.key(b'\n');
        form.reply(b"Done");
        form.key(b'!');
        assert_eq!(form.key(confirmation), N::Paint);
        assert_eq!(form.key(0), N::Paint);
        assert_eq!(form.fields()[0], b"NOTES PAUSED");
        assert_eq!(form.key(b'd'), N::Paint);
        assert_eq!(form.key(b'r'), N::Paint);
        assert_eq!(form.key(b'\n'), N::Paint);
        assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    }
}

fn open_note_for_copy() -> desktop_notes::Notes {
    let mut form = desktop_notes::Notes::new();
    form.key(b'o');
    for &key in b"source" { form.key(key); }
    assert!(matches!(form.key(b'\n'), desktop_notes::Action::Submit(terminal_fs::Command::Read(_))));
    form.reply(b"Dfirst");
    form
}

#[test]
fn notes_save_copy_uses_create_only_and_preserves_draft_after_rejection() {
    use desktop_notes::Action as N;
    use terminal_fs::Command;
    let mut form = open_note_for_copy();
    form.key(b'!');
    assert_eq!(form.key(0x10), N::Paint);
    assert_eq!(form.fields()[0], b"SAVE NOTE COPY");
    for &key in b"source" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[3], b"USE A DIFFERENT NAME");
    for _ in 0..6 { form.key(8); }
    for &key in b"copy" { assert_eq!(form.key(key), N::Paint); }
    let N::Submit(Command::CreateNote { name, bytes, len }) = form.key(b'\n') else {
        panic!("Copy must use create-only storage");
    };
    assert_eq!(name.as_bytes(), b"copy");
    assert_eq!(&bytes[..usize::from(len)], b"first!");
    assert_eq!(form.key(b'\n'), N::Paint);
    form.reply(b"E");
    assert_eq!(form.fields()[1], b"copy");
    assert_eq!(form.fields()[3], b"COPY NOT SAVED");
    assert_eq!(form.key(0x10), N::Paint);
    assert_eq!(form.fields()[1], b"first!");
    assert_eq!(form.fields()[2], b"source");
    form.key(0x10);
    for &key in b"fork" { form.key(key); }
    assert!(matches!(form.key(b'\n'), N::Submit(Command::CreateNote { .. })));
    form.reply(b"O");
    assert_eq!(form.fields()[0], b"NOTE COPY SAVED");
    assert_eq!(form.fields()[2], b"fork");
}

#[test]
fn notes_copy_name_never_silently_truncates_and_input_loss_cancels_it() {
    use desktop_notes::Action as N;
    let mut form = open_note_for_copy();
    form.key(0x10);
    for &key in b"12345678901234" { form.key(key); }
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[3], b"MAX 13 USE BACKSPACE");
    form.key(0);
    assert_eq!(form.fields()[0], b"NOTES PAUSED");
    form.reply(b"O"); // An old reply cannot re-open a canceled copy.
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
}

#[test]
fn notes_review_and_help_navigation_never_issue_storage_requests() {
    use desktop_notes::Action as N;
    let mut form = open_note_for_copy();
    form.key(b'!');
    for (heading, body) in [(b"SAVED TEXT PREVIEW".as_slice(), b"first".as_slice()),
                            (b"DRAFT TEXT PREVIEW".as_slice(), b"first!".as_slice()),
                            (b"SAVED TEXT PREVIEW".as_slice(), b"first".as_slice())] {
        assert_eq!(form.key(0x0e), N::Paint);
        assert_eq!(form.fields()[0], heading);
        assert_eq!(form.fields()[1], body);
    }
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[1], b"first!");
    form.key(b'\t');
    assert_eq!(form.key(b'd'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    assert_eq!(form.fields()[3], b"DRAFT DISCARDED");
    assert_eq!(form.key(b'\t'), N::Close);

    let mut form = desktop_notes::Notes::new();
    form.key(b'h');
    assert_eq!(form.fields()[0], b"NOTES HELP 1 OF 6 BACK");
    assert_eq!(form.fields()[3], b"PREV  NEXT   1-6 KEYS");
    for _ in 0..8 { assert_eq!(form.key(0x0e), N::Paint); }
    assert_eq!(form.fields()[0], b"NOTES HELP 6 OF 6 BACK");
    assert_eq!(form.key(0x10), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES HELP 5 OF 6 BACK");
    assert_eq!(form.key(b'3'), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES HELP 3 OF 6 BACK");
    assert_eq!(form.key(b'9'), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES HELP 3 OF 6 BACK");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
}

#[test]
fn notes_help_all_topics_are_direct_read_only_and_keep_session_data() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    successful_note_open(&mut form, b"alpha");
    let mut form = Notes::with_recents(form.recents());
    assert_eq!(form.key(b'h'), N::Paint);
    for (key, first, second) in [
        (b'1', b"N NEW B BROWSE".as_slice(), b"O OPEN BY NAME".as_slice()),
        (b'2', b"R RECENT P FAVORITES", b"ENTER OPENS CHOSEN"),
        (b'3', b"ENTER SAVES CHANGES", b"UP COPIES OPEN NOTE"),
        (b'4', b"DOWN REVIEWS CHANGES", b"REVIEW T OPENS TOOLS"),
        (b'5', b"TAB THEN S SHELVES", b"S SHELF SESSION ONLY"),
        (b'6', b"V REVIEW SAVED TEXT", b"ENTER CHECKS READBACK"),
    ] {
        assert_eq!(form.key(key), N::Paint);
        assert_eq!(form.fields()[1], first);
        assert_eq!(form.fields()[2], second);
        for irrelevant in [b'o', b'b', b'n', b'v', b'p', b'r', b's', b'7'] {
            assert_eq!(form.key(irrelevant), N::Paint);
            assert_eq!(form.fields()[1], first);
        }
    }
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    assert_eq!(form.key(b'r'), N::Paint);
    assert_eq!(form.fields()[0], b"RECENT NOTES      BACK");
    assert_eq!(form.fields()[1], b"alpha");
}

fn successful_note_open(form: &mut desktop_notes::Notes, text: &[u8]) {
    use desktop_notes::Action as N;
    form.key(b'o');
    for &key in text { form.key(key); }
    let N::Submit(terminal_fs::Command::Read(name)) = form.key(b'\n') else {
        panic!("open request expected");
    };
    assert_eq!(name.as_bytes(), text);
    form.reply(b"Dbody");
    assert_eq!(form.key(b'\t'), N::Close);
}

#[test]
fn recent_notes_are_bounded_deduplicated_and_reopen_through_the_read_broker() {
    use desktop_notes::{Action as N, Notes, Recents};
    let mut cache = Recents::new();
    for name in [b"one".as_slice(), b"two", b"three", b"four", b"five", b"three"] {
        let mut form = Notes::with_recents(cache);
        successful_note_open(&mut form, name);
        cache = form.recents();
    }
    let mut form = Notes::with_recents(cache);
    form.key(b'r');
    for name in [b"three".as_slice(), b"five", b"four", b"two", b"two"] {
        assert_eq!(form.fields()[1], name);
        assert_eq!(form.key(0x0e), N::Paint);
    }
    let N::Submit(terminal_fs::Command::Read(name)) = form.key(b'\n') else {
        panic!("recent selections must re-authorize a read through the broker");
    };
    assert_eq!(name.as_bytes(), b"two");
    assert_eq!(form.key(b'\n'), N::Paint);
    form.reply(b"E");
    assert_eq!(form.fields()[3], b"COULD NOT OPEN NOTE");
    assert_eq!(form.key(b'd'), N::Paint);
    assert_eq!(form.fields()[1], b"four");
}

#[test]
fn clearing_recent_note_names_never_changes_files_or_survives_a_new_session() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    successful_note_open(&mut form, b"one");
    let mut form = Notes::with_recents(form.recents());
    form.key(b'r');
    assert_eq!(form.key(b'c'), N::Paint);
    assert_eq!(form.fields()[2], b"FILES ARE NOT DELETED");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.key(b'c'), N::Paint);
    assert_eq!(form.key(b'y'), N::Paint);
    assert_eq!(form.fields()[1], b"NO RECENT NOTES");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Close);
    let mut fresh = Notes::new();
    fresh.key(b'r');
    assert_eq!(fresh.fields()[1], b"NO RECENT NOTES");
}

#[test]
fn note_edit_tools_use_or_cancel_locally_and_only_form_enter_can_save() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    for &key in b"ndaily\nabc" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.key(0x0e), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES EDIT TOOLS");
    for &key in b"hiX\tq" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"abc");
    assert_eq!(form.key(0x0e), N::Paint);
    for &key in b"hiX\t\n" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"Xabc");
    let N::Submit(terminal_fs::Command::CreateNote { bytes, len, .. }) = form.key(b'\n') else {
        panic!("save belongs to the normal Notes form");
    };
    assert_eq!(&bytes[..usize::from(len)], b"Xabc");
}

#[test]
fn workbench_cannot_resume_after_input_loss_and_opens_from_existing_draft_review() {
    use desktop_notes::Action as N;
    let mut form = open_note_for_copy();
    form.key(b'!');
    form.key(0x0e);
    assert_eq!(form.key(b't'), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES EDIT TOOLS");
    form.key(b'i');
    form.key(b'x');
    assert_eq!(form.key(0), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES PAUSED");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
}

#[path="../src/ui/terminal/terminal_broker.rs"]
mod notes_input_broker;
use notes_input_broker as terminal_broker;

#[test]
fn discard_stays_in_the_edit_session_until_a_physical_tab_closes_it() {
    use desktop_notes::{Action as NotesAction, Notes};
    use notes_input_broker::{Decision, Exchange};

    let mut form = Notes::new();
    for &key in b"ntest\ntext\td\t" {
        let action = form.key(key);
        let (reply, expected): (&[u8], _) = match action {
            NotesAction::Paint => (b"A", Decision::Complete(true)),
            NotesAction::Close => (b"C", Decision::Complete(false)),
            NotesAction::Submit(_) | NotesAction::LongSubmit(_) | NotesAction::LargeSubmit(_) | NotesAction::ListShared => panic!("discard cannot dispatch storage"),
        };
        assert_eq!(Exchange::new(key, false).observe(reply), Ok(expected));
    }
}

#[test]
fn finding_text_never_dispatches_storage_and_moves_the_actual_edit_cursor() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    for &key in b"ndaily\none two one" { assert_eq!(form.key(key), N::Paint); }
    for &key in &[0x0e, b'5', b'o', b'n', b'e', b'\n', 0x0e, b'\n'] {
        assert_eq!(form.key(key), N::Paint);
    }
    assert_eq!(&form.fields()[2][..17], b"COL 09 USED 11/20");
    assert_eq!(form.fields()[1], b"one two one");
    for &key in b"iX\t\n" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"one two Xone");
    let N::Submit(terminal_fs::Command::CreateNote { bytes, len, .. }) = form.key(b'\n') else {
        panic!("only a separate Enter in the Notes form can save");
    };
    assert_eq!(&bytes[..usize::from(len)], b"one two Xone");
}

#[test]
fn notes_clipboard_returns_to_edit_tools_and_keeps_save_separate() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    for &key in b"ntoday\nhello" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.key(0x0e), N::Paint);
    for &key in b"6hx" { assert_eq!(form.key(key), N::Paint); }
    assert!(form.fields()[1].is_empty());
    assert_eq!(form.key(b'v'), N::Paint);
    assert_eq!(form.fields()[1], b"hello");
    assert_eq!(form.key(b'\r'), N::Paint);
    assert_eq!(form.fields()[0], b"NOTE TEXT");
    let N::Submit(terminal_fs::Command::CreateNote { bytes, len, .. }) = form.key(b'\n') else {
        panic!("only the ordinary Notes form can issue the explicit save");
    };
    assert_eq!(&bytes[..usize::from(len)], b"hello");
}

#[test]
fn command_guide_pin_is_independent_of_search_and_rejects_mutations(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help pin".as_slice(),b"GUIDE PIN USE UNPIN".as_slice()),
  (b"guide pinned",b"NO PINNED EXAMPLE"),
  (b"guide pin",b"NO GUIDE MATCH"),
  (b"guide find list",b"ls"),
  (b"guide pin",b"EXAMPLE PINNED"),
  (b"guide pin",b"ALREADY PINNED"),
  (b"guide find stat",b"stat"),
  (b"guide pinned",b"ls"),
  (b"guide find remove",b"rm note"),
  (b"guide pin",b"READ EXAMPLES ONLY"),
  (b"guide find nonexistent",b"NO GUIDE MATCH"),
  (b"guide pinned",b"ls"),
  (b"guide all",b"cat"),
  (b"guide pin",b"EXAMPLE PINNED"),
  (b"guide pinned",b"cat"),
  (b"guide unpin",b"EXAMPLE UNPINNED"),
  (b"guide use",b"NO PINNED EXAMPLE"),
  (b"guide unpin",b"NO PINNED EXAMPLE"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn command_guide_pin_only_stages_unsent_read_and_is_session_local(){
 let mut e=terminal_line::DeskEditor::new();
 response(&mut e,b"guide find list",b"ls");
 response(&mut e,b"guide pin",b"EXAMPLE PINNED");
 assert_eq!(e.feed(0),Action::Invalid);
 assert_eq!(desk_enter(&mut e,b"guide use"),Action::Invalid);
 assert_eq!(desk_enter(&mut e,b"guide use"),Action::Changed);
 desk_display(&e,b"> ls");
 assert_eq!(e.feed(b'\t'),Action::Leave);
 response(&mut e,b"history",b"READ HISTORY: 0");
 assert_eq!(desk_enter(&mut e,b"guide use"),Action::Changed);
 assert_eq!(e.feed(b'\n'),Action::List);
 response(&mut e,b"history",b"READ HISTORY: 1");
 let mut fresh=terminal_line::DeskEditor::new();
 response(&mut fresh,b"guide pinned",b"NO PINNED EXAMPLE");
}

#[test]
fn terminal_filename_preflight_reports_only_valid_spelling_and_path_lengths(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help tools".as_slice(),b"CHECKNAME CALC MEASURE".as_slice()),
  (b"checkname",b"ENTER A FILE NAME"),
  (b"checkname readme",b"VALID SHARED NAME"),
  (b"checkname p_1-2.md",b"VALID SHARED NAME"),
  (b"checkname abcdefghijklm",b"VALID SHARED NAME"),
  (b"checkname abcdefghijklmn",b"SHARED NAME TOO LONG"),
  (b"checkname ../note",b"INVALID FILE NAME"),
  (b"checkname .",b"INVALID FILE NAME"),
  (b"checkname ",b"INVALID FILE NAME"),
  (b"checkedit abcd",b"VALID EDIT NAME"),
  (b"checkedit abcde",b"EDIT NAME TOO LONG"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn terminal_calculator_handles_signed_values_and_refuses_overflow(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"calc 128 div 8".as_slice(),b"RESULT 16".as_slice()),
  (b"calc -20 add 3",b"RESULT -17"),
  (b"calc 5 sub 10",b"RESULT -5"),
  (b"calc  7 mul  8",b"RESULT 56"),
  (b"calc -17 rem 3",b"RESULT -2"),
  (b"calc 1 div 0",b"DIVIDE BY ZERO"),
  (b"calc -2147483648 div -1",b"NUMBER OUT OF RANGE"),
  (b"calc 2147483647 add 1",b"NUMBER OUT OF RANGE"),
  (b"calc -2147483648 add 0",b"RESULT -2147483648"),
  (b"calc 1 pow 2",b"ADD SUB MUL DIV REM"),
  (b"calc 1 add 2 extra",b"USE CALC A ADD B"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn terminal_text_meter_counts_literal_spaces_without_persisting_anything(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"measure hello world".as_slice(),b"BYTES 11 WORDS 2".as_slice()),
  (b"measure ",b"BYTES 0 WORDS 0"),
  (b"measure  a  b ",b"BYTES 6 WORDS 2"),
  (b"measure   ",b"BYTES 2 WORDS 0"),
  (b"measure write note",b"BYTES 10 WORDS 2"),
  (b"measure 123456789012345678901234",b"BYTES 24 WORDS 1"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
 assert_eq!(desk_enter(&mut e,b"measure 1234567890123456789012345"),Action::Invalid);
}

#[test]
fn terminal_radix_converts_both_directions_and_checks_u32_bounds(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help utilities".as_slice(),b"RADIX DURATION LOCATE".as_slice()),
  (b"radix",b"RADIX 255 OR 0XFF"),
  (b"radix 0",b"HEX 0"),
  (b"radix 255",b"HEX FF"),
  (b"radix 4294967295",b"HEX FFFFFFFF"),
  (b"radix 0xfF",b"DEC 255"),
  (b"radix 0XFFFFFFFF",b"DEC 4294967295"),
  (b"radix 0x",b"USE U32 DEC OR HEX"),
  (b"radix 0x100000000",b"USE U32 DEC OR HEX"),
  (b"radix 4294967296",b"USE U32 DEC OR HEX"),
  (b"radix -1",b"USE U32 DEC OR HEX"),
  (b"radix 255 ",b"USE U32 DEC OR HEX"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn terminal_duration_formats_seconds_without_using_the_clock(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help duration".as_slice(),b"DURATION SECONDS".as_slice()),
  (b"duration 0",b"0H 0M 0S"),
  (b"duration 59",b"0H 0M 59S"),
  (b"duration 60",b"0H 1M 0S"),
  (b"duration 3599",b"0H 59M 59S"),
  (b"duration 3661",b"1H 1M 1S"),
  (b"duration 90061",b"25H 1M 1S"),
  (b"duration 4294967295",b"1193046H 28M 15S"),
  (b"duration 4294967296",b"USE U32 SECONDS"),
  (b"duration 0x01",b"USE U32 SECONDS"),
  (b"duration -1",b"USE U32 SECONDS"),
  (b"duration 1 2",b"USE U32 SECONDS"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn terminal_locate_reports_literal_overlaps_with_one_based_positions(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help locate".as_slice(),b"LOCATE NEEDLE=TEXT".as_slice()),
  (b"locate an=banana",b"FIRST 2 HITS 2"),
  (b"locate aa=aaaa",b"FIRST 1 HITS 3"),
  (b"locate aa=AaAa",b"NO LITERAL MATCH"),
  (b"locate a=0123456789a",b"FIRST 11 HITS 1"),
  (b"locate  =a b c",b"FIRST 2 HITS 2"),
  (b"locate +=a+=+",b"FIRST 2 HITS 2"),
  (b"locate a=file",b"NO LITERAL MATCH"),
  (b"locate long=a",b"NO LITERAL MATCH"),
  (b"locate a=",b"NEED TERM AND TEXT"),
  (b"locate =text",b"NEED TERM AND TEXT"),
  (b"locate a b",b"USE LOCATE TERM=TEXT"),
  (b"locate w=write note",b"FIRST 1 HITS 1"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
 assert_eq!(desk_enter(&mut e,b"locate a=123456789012345678901234"),Action::Invalid);
 // An invalid control byte poisons the entire command, not just the prefix.
 assert_eq!(e.feed(0),Action::Invalid);
 assert_eq!(desk_enter(&mut e,b"locate a=banana"),Action::Invalid);
 response(&mut e,b"locate a=banana",b"FIRST 2 HITS 3");
}

#[test]
fn notes_browse_requires_separate_enter_for_list_and_open() {
    use desktop_notes::{Action as N, Notes};
    use notes_input_broker::{Decision, Exchange};
    let mut form = Notes::new();
    assert_eq!(form.key(b'b'), N::Paint);
    assert_eq!(form.key(b'\n'), N::ListShared);
    assert_eq!(Exchange::new(b'b', false).observe(b"J"), Ok(Decision::Denied));
    let mut open = Exchange::new(b'\n', false);
    assert_eq!(open.observe(b"J"), Ok(Decision::Dispatch));
    assert_eq!(open.observe(b"J"), Err(()));
    form.reply(b"Jf:ZETA\nd:folder\nf:alpha.TXT\nf:beta\n");
    assert_eq!(form.fields()[1], b"alpha.TXT");
    form.key(0x0e);
    assert_eq!(form.fields()[1], b"beta");
    form.key(b'f');
    form.key(b'T');
    form.key(b'X');
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[1], b"alpha.TXT");
    assert_eq!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(
        terminal_fs::Name::parse(b"alpha.TXT").unwrap())));
    form.reply(b"Dhello");
    assert_eq!(form.fields()[1], b"hello");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[3], b"NO CHANGES TO SAVE");
}

#[test]
fn notes_catalog_refresh_rejects_incomplete_duplicate_and_stale_entries() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:abc\nf:xyz\n");
    form.key(b'f');
    form.key(b'x');
    form.key(b'\n');
    assert_eq!(form.fields()[1], b"xyz");
    form.key(b'f');
    form.key(b'y');
    form.key(b'\t');
    assert_eq!(form.fields()[1], b"xyz");
    assert_eq!(form.key(b'r'), N::Paint);
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:xyz\nf:xyz\n");
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    assert_eq!(form.key(b'\n'), N::Paint);
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:xyz");
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    form.key(b'r');
    form.key(b'\n');
    form.reply(b"Jf:abc\nf:xyz\n");
    assert_eq!(form.fields()[1], b"xyz");
}

#[test]
fn notes_catalog_open_failure_keeps_results_and_no_match_cannot_read() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    form.key(b'\n');
    form.reply(b"Jf:readme\nd:a.txt\nf:12345678901234\n");
    assert_eq!(form.fields()[1], b"readme");
    form.key(0x0e);
    assert_eq!(form.fields()[1], b"readme");
    assert!(matches!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(_))));
    form.reply(b"E");
    assert_eq!(form.fields()[1], b"readme");
    form.key(b'f');
    form.key(b'z');
    form.key(b'\n');
    assert_eq!(form.fields()[1], b"NO MATCHING FILES");
    assert_eq!(form.key(b'\n'), N::Paint);
    form.key(b'\t');
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
}

#[test]
fn notes_browse_empty_no_match_and_failed_list_have_distinct_recovery() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"J");
    assert_eq!(form.fields()[1], b"NO BROWSABLE FILES");
    assert_eq!(form.fields()[2], b"O OPEN BY NAME");
    assert_eq!(form.key(b'\n'), N::Paint);
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jd:subdir\nf:12345678901234\n");
    assert_eq!(form.fields()[1], b"NO BROWSABLE FILES");
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:readme\n");
    for key in [b'f', b'z', b'\n'] { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"NO MATCHING FILES");
    assert_eq!(form.fields()[2], b"C CLEAR  F FILTER");
    assert_eq!(form.key(b'C'), N::Paint);
    assert_eq!(form.fields()[1], b"readme");
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    let oversized = b"Jf:aaaaaaaaaaaaa\nf:bbbbbbbbbbbbb\nf:ccccccccccccc\nf:ddddddddddddd\n";
    assert!(terminal_fs::shared_listing::parse(&oversized[1..]).is_ok());
    form.reply(oversized);
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    assert_eq!(form.fields()[2], b"O OPEN BY NAME");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'O'), N::Paint);
    assert_eq!(form.fields()[0], b"OPEN NOTE NAME");
    assert_eq!(form.key(b'\n'), N::Paint); // Empty input can't dispatch.
    for &key in b"readme" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    assert_eq!(form.key(b'o'), N::Paint);
    assert_eq!(form.fields()[1], b"");
    for &key in b"readme" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(
        terminal_fs::Name::parse(b"readme").unwrap())));
    form.reply(b"E");
    assert_eq!(form.fields()[3], b"COULD NOT OPEN NOTE");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    form.key(b'o');
    for &key in b"readme" { assert_eq!(form.key(key), N::Paint); }
    assert!(matches!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(_))));
    form.reply(b"Dhello");
    assert_eq!(form.fields()[0], b"NOTE TEXT");
    assert_eq!(form.key(b'\n'), N::Paint);
    // Open by Name from an unavailable Browse listing returns to that
    // recovery state without a directory request or a stale read.
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"FIND SHARED NOTES BACK");
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    assert_eq!(form.key(b'\t'), N::Close);
}

#[test]
fn files_handoff_requires_confirmation_and_never_substitutes_a_stale_name() {
    use desktop_notes::{Action as N, Notes, Recents};
    use terminal_fs::{Command, Name};
    let name = Name::parse(b"a").unwrap();
    let mut form = Notes::from_files(Recents::new(), name).unwrap();
    assert_eq!(form.fields()[0], b"OPEN FILE IN NOTES");
    assert_eq!(form.fields()[1], b"a");
    assert_eq!(form.key(b'x'), N::Paint);
    assert_eq!(form.fields()[1], b"a");
    assert_eq!(form.key(b'\t'), N::Close);
    let mut form = Notes::from_files(Recents::new(), name).unwrap();
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(name)));
    assert_eq!(form.key(b'\n'), N::Paint);
    form.reply(b"E");
    assert_eq!(form.fields()[3], b"UNREADABLE OR NOT TEXT");
    assert_eq!(form.fields()[1], b"a");
    assert_eq!(form.key(b'\t'), N::Close);
    let mut form = Notes::from_files(Recents::new(), name).unwrap();
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(name)));
    form.reply(b"Dhello");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[3], b"NO CHANGES TO SAVE");
    assert!(Notes::from_files(Recents::new(), Name::parse(b"12345678901234").unwrap()).is_none());
}

fn keys(notes: &mut desktop_notes::Notes, input: &[u8]) {
    for key in input {
        assert_eq!(notes.key(*key), desktop_notes::Action::Paint);
    }
}

#[test]
fn verification_requires_enter_and_checks_exact_bytes() {
    let mut notes = desktop_notes::Notes::new();
    keys(&mut notes, b"na\nviolet");
    assert!(matches!(notes.key(b'\n'), desktop_notes::Action::Submit(terminal_fs::Command::CreateNote { .. })));
    notes.reply(b"O");
    keys(&mut notes, b"v\t");
    assert_eq!(notes.fields()[0], b"NOTE SAVED");
    for (reply, expected) in [
        (&b"Dviolet"[..], &b"EXACT TEXT MATCH"[..]),
        (&b"Dviolet "[..], &b"SAVED TEXT DIFFERS"[..]),
        (&b"E"[..], &b"CANNOT READ SAVED TEXT"[..]),
        (&b"XL"[..], &b"FILE OVER 20 BYTES"[..]),
        (&b"XB"[..], &b"NOT PLAIN TEXT"[..]),
    ] {
        keys(&mut notes, b"V");
        assert_eq!(notes.fields()[2], b"a");
        assert_eq!(notes.key(b'\n'), desktop_notes::Action::Submit(terminal_fs::Command::Read(terminal_fs::Name::parse(b"a").unwrap())));
        keys(&mut notes, b"\nv\t");
        notes.reply(reply);
        assert_eq!(notes.fields()[3], expected);
        keys(&mut notes, b"\t");
        assert_eq!(notes.fields()[1], b"violet");
    }
}

#[test]
fn copy_receipt_verifies_the_copy_without_refocusing_the_original() {
    let mut notes = desktop_notes::Notes::new();
    keys(&mut notes, b"oa");
    assert!(matches!(notes.key(b'\n'), desktop_notes::Action::Submit(terminal_fs::Command::Read(_))));
    notes.reply(b"Dviolet");
    keys(&mut notes, b"x\x10fork");
    assert!(matches!(notes.key(b'\n'), desktop_notes::Action::Submit(terminal_fs::Command::CreateNote { .. })));
    notes.reply(b"O");
    keys(&mut notes, b"v");
    assert_eq!(notes.fields()[2], b"fork");
    assert_eq!(notes.key(b'\r'), desktop_notes::Action::Submit(terminal_fs::Command::Read(terminal_fs::Name::parse(b"fork").unwrap())));
    notes.reply(b"Dvioletx");
    assert_eq!(notes.fields()[3], b"EXACT TEXT MATCH");
    keys(&mut notes, b"\n");
    assert_eq!(notes.fields()[2], b"fork");
    assert_eq!(notes.key(b'\t'), desktop_notes::Action::Close);
}

#[test]
fn failed_save_keeps_the_draft_without_a_verification_receipt() {
    let mut notes = desktop_notes::Notes::new();
    keys(&mut notes, b"na\nviolet");
    assert!(matches!(notes.key(b'\n'), desktop_notes::Action::Submit(terminal_fs::Command::CreateNote { .. })));
    notes.reply(b"E");
    assert_eq!(notes.fields()[3], b"NOT SAVED DRAFT KEPT");
    keys(&mut notes, b"v");
    assert_eq!(notes.fields()[1], b"violetv");
}

#[test]
fn notes_browse_options_are_local_and_preserve_selection() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    assert_eq!(form.key(b'b'), N::Paint);
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:alpha\nf:beta\nf:readme\nd:folder\n");
    assert_eq!(form.fields()[1], b"alpha");
    for &key in b"is" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"BROWSE OPTIONS");
    assert_eq!(form.fields()[1], b"03 OF 03");
    assert_eq!(form.fields()[2], b"CONTAINS Z TO A");
    assert_eq!(form.key(b'\n'), N::Paint); // Options never opens a file.
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"alpha");
    assert_eq!(form.key(b'h'), N::Paint);
    assert_eq!(form.fields()[1], b"readme");
    assert_eq!(form.key(b'e'), N::Paint);
    assert_eq!(form.fields()[1], b"alpha");
    for &key in b"fa\ni" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"01 OF 03");
    assert_eq!(form.key(b'm'), N::Paint);
    assert_eq!(form.fields()[1], b"01 OF 01");
    assert_eq!(form.fields()[2], b"PREFIX Z TO A");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"alpha");
    assert_eq!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(
        terminal_fs::Name::parse(b"alpha").unwrap())));
}

#[test]
fn notes_browse_rules_survive_refresh_without_stale_selection() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:alpha\nf:beta\nf:ALP\n");
    for &key in b"fAL\nism\t" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"ALP");
    assert_eq!(form.key(b'h'), N::Paint);
    assert_eq!(form.fields()[1], b"alpha");
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:ALP\nf:beta\n");
    assert_eq!(form.fields()[1], b"ALP");
    form.key(b'i');
    assert_eq!(form.fields()[1], b"01 OF 01");
    assert_eq!(form.fields()[2], b"PREFIX Z TO A");
    form.key(b'\t');
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:beta\n");
    assert_eq!(form.fields()[1], b"NO MATCHING FILES");
    form.key(b'i');
    assert_eq!(form.fields()[1], b"00 OF 00");
    assert_eq!(form.key(b'\n'), N::Paint);
    form.key(b'\t');
    assert_eq!(form.key(b'\n'), N::Paint);
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:ALP"); // Incomplete listing clears names and counts.
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    assert_eq!(form.key(b'i'), N::Paint);
    assert_eq!(form.fields()[1], b"LIST UNAVAILABLE");
    assert_eq!(form.key(b'\n'), N::Paint);
}

#[test]
fn favorite_notes_survive_history_clear_and_open_only_by_explicit_read() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut initial = Notes::new();
    successful_note_open(&mut initial, b"one");
    let mut form = Notes::with_recents(initial.recents());
    for &key in b"rpp" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[3], b"ALREADY FAVORITE");
    for &key in b"cy\tp" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"FAVORITE NOTES    BACK");
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(Name::parse(b"one").unwrap())));
    assert_eq!(form.key(b'\n'), N::Paint);
    form.reply(b"E");
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.fields()[3], b"COULD NOT OPEN NOTE");
    assert_eq!(form.key(b'd'), N::Paint);
    assert_eq!(form.fields()[1], b"NO FAVORITE NOTES");
    assert_eq!(form.key(b'\n'), N::Paint);
    let mut fresh = Notes::new();
    fresh.key(b'p');
    assert_eq!(fresh.fields()[1], b"NO FAVORITE NOTES");
}

#[test]
fn pin_from_validated_browse_is_bounded_and_priority_is_reversible() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:a\nf:b\nf:c\nf:d\nf:e\nd:folder\n");
    for index in 0..5 {
        assert_eq!(form.key(b'p'), N::Paint);
        assert_eq!(form.fields()[3], if index == 4 { b"FAVORITES FULL".as_slice() }
            else { b"NOTE PINNED".as_slice() });
        assert_eq!(form.key(0x0e), N::Paint);
    }
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'p'), N::Paint);
    for name in [b"a".as_slice(), b"b", b"c", b"d", b"d"] {
        assert_eq!(form.fields()[1], name);
        assert_eq!(form.key(0x0e), N::Paint);
    }
    assert_eq!(form.key(b'm'), N::Paint);
    assert_eq!(form.fields()[1], b"d");
    assert_eq!(form.key(b'd'), N::Paint);
    assert_eq!(form.fields()[1], b"a");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Close);
    let mut reopened = Notes::with_recents(form.recents());
    reopened.key(b'p');
    assert_eq!(reopened.fields()[1], b"a");
}

#[test]
fn browse_rule_review_reset_and_undo_restore_exact_filter_and_selection() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:alpha\nf:alpine\nf:beta\n");
    for &key in b"fal\nismq" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"ACTIVE BROWSE RULES");
    assert_eq!(form.fields()[1], b"al");
    assert_eq!(form.fields()[2], b"PREFIX Z TO A");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'c'), N::Paint);
    assert_eq!(form.fields()[1], b"NO NAME FILTER");
    assert_eq!(form.fields()[2], b"CONTAINS A TO Z");
    assert_eq!(form.key(b'c'), N::Paint);
    assert_eq!(form.key(b'u'), N::Paint);
    assert_eq!(form.fields()[1], b"al");
    assert_eq!(form.fields()[2], b"PREFIX Z TO A");
    assert_eq!(form.key(b'u'), N::Paint);
    assert_eq!(form.fields()[3], b"NO PRIOR RULES");
    for &key in b"\t\t" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"alpha");
    assert_eq!(form.key(b'a'), N::Paint);
    assert_eq!(form.fields()[1], b"alpha");
}

#[test]
fn browse_undo_reconciles_missing_selection_after_refresh() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:alpha\nf:beta\nf:readme\n");
    for &key in b"fa\nism\t" { assert_eq!(form.key(key), N::Paint); }
    // Previous state was contains + descending, selected alpha.
    form.key(b'r');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:readme\nf:beta\n");
    assert_eq!(form.fields()[1], b"NO MATCHING FILES");
    for &key in b"iqu\t\t" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"readme");
    assert_eq!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(
        terminal_fs::Name::parse(b"readme").unwrap())));
}

#[test]
fn pin_inspection_changes_names_only_and_returns_to_source_selection() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:a\nf:b\n");
    form.key(0x0e);
    for &key in b"vp" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"NOTE PIN STATUS");
    assert_eq!(form.fields()[1], b"b");
    assert_eq!(form.fields()[2], b"PINNED IN FAVORITES");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.key(b'u'), N::Paint);
    assert_eq!(form.fields()[2], b"NOT PINNED");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"b");
    assert_eq!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(
        terminal_fs::Name::parse(b"b").unwrap())));
    form.reply(b"Dbody");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"b");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Close);
    let mut reopened = Notes::with_recents(form.recents());
    for &key in b"rvp\t\tp" { assert_eq!(reopened.key(key), N::Paint); }
    assert_eq!(reopened.fields()[0], b"FAVORITE NOTES    BACK");
    assert_eq!(reopened.fields()[1], b"b");
}

#[test]
fn pin_go_opens_exact_favorite_and_restores_filtered_browse_without_reads() {
    use desktop_notes::{Action as N, Notes};
    let mut f=Notes::new();
    f.key(b'b');assert_eq!(f.key(b'\n'),N::ListShared);
    f.reply(b"Jf:alpha\nf:alpine\nf:beta\n");
    for &k in b"fal\nv" { assert_eq!(f.key(k),N::Paint); }
    assert_eq!(f.fields()[1],b"alpha");
    assert_eq!(f.key(b'g'),N::Paint);assert_eq!(f.fields()[3],b"PIN BEFORE GO");
    for &k in b"p\t" { assert_eq!(f.key(k),N::Paint); }
    assert_eq!(f.key(0x0e),N::Paint);assert_eq!(f.fields()[1],b"alpine");
    for &k in b"vpg" { assert_eq!(f.key(k),N::Paint); }
    assert_eq!(f.fields()[0],b"FAVORITE NOTES    BACK");assert_eq!(f.fields()[1],b"alpine");
    assert_eq!(f.key(0x10),N::Paint);assert_eq!(f.fields()[1],b"alpha");
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.fields()[0],b"NOTE PIN STATUS");
    assert_eq!(f.fields()[1],b"alpine");
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.fields()[0],b"FIND SHARED NOTES BACK");
    assert_eq!(f.fields()[1],b"alpine");
    f.key(b'i');assert_eq!(f.fields()[2],b"CONTAINS A TO Z");
    f.key(b'\t');assert_eq!(f.fields()[1],b"alpine");
}
#[test]
fn pin_go_restores_recent_source_by_name_after_real_read_reorders_history() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut f=Notes::new();successful_note_open(&mut f,b"alpha");
    let mut f=Notes::with_recents(f.recents());successful_note_open(&mut f,b"beta");
    let mut f=Notes::with_recents(f.recents());f.key(b'r');
    assert_eq!(f.fields()[1],b"beta");f.key(b'p');f.key(0x0e);f.key(b'p');f.key(0x10);
    for &k in b"vg" { assert_eq!(f.key(k),N::Paint); }
    assert_eq!(f.fields()[1],b"beta");f.key(0x0e);assert_eq!(f.fields()[1],b"alpha");
    assert_eq!(f.key(b'\n'),N::Submit(Command::Read(Name::parse(b"alpha").unwrap())));
    f.reply(b"Dbody");
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.fields()[0],b"FAVORITE NOTES    BACK");
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.fields()[0],b"NOTE PIN STATUS");
    assert_eq!(f.fields()[1],b"beta");f.key(b'\t');assert_eq!(f.fields()[1],b"beta");
    f.key(0x10);assert_eq!(f.fields()[1],b"alpha");
}

#[test]
fn pin_go_does_not_retarget_when_source_is_displaced_from_recents() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut f=Notes::new();successful_note_open(&mut f,b"old");
    let mut f=Notes::with_recents(f.recents());f.key(b'r');f.key(b'p');f.key(b'\t');
    for name in [b"a".as_slice(),b"b",b"c",b"d"] {
        successful_note_open(&mut f,name);f=Notes::with_recents(f.recents());
    }
    f.key(b'r');for _ in 0..3 {f.key(0x0e);}
    assert_eq!(f.fields()[1],b"a");f.key(b'p');f.key(b'v');f.key(b'g');
    assert_eq!(f.fields()[1],b"a");f.key(0x10);
    assert_eq!(f.key(b'\n'),N::Submit(Command::Read(Name::parse(b"old").unwrap())));
    f.reply(b"Dbody");f.key(b'\t');assert_eq!(f.fields()[0],b"FAVORITE NOTES    BACK");
    f.key(b'\t');assert_eq!(f.fields()[0],b"RECENT NOTES      BACK");
    assert_eq!(f.fields()[3],b"SOURCE NOT IN HISTORY");assert_ne!(f.fields()[1],b"a");
    f.key(b'\t');f.key(b'p');assert_eq!(f.fields()[1],b"old");
    f.key(b'\t');assert_eq!(f.fields()[0],b"HOME CANVAS NOTES");
}

#[test]
fn clean_and_discarded_browse_note_returns_to_same_filtered_selection() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:alpha\nf:alpine\nf:beta\n");
    for &key in b"fal\nism\t" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"alpha");
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(Name::parse(b"alpha").unwrap())));
    form.reply(b"Dbody");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"FIND SHARED NOTES BACK");
    assert_eq!(form.fields()[1], b"alpha");
    form.key(b'i');
    assert_eq!(form.fields()[2], b"PREFIX Z TO A");
    form.key(b'\t');
    assert_eq!(form.key(0x10), N::Paint);
    assert_eq!(form.fields()[1], b"alpine");
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(Name::parse(b"alpine").unwrap())));
    form.reply(b"Doriginal");
    for &key in b"x\t" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"DISCARD THIS DRAFT");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[1], b"originalx");
    for &key in b"\td" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"FIND SHARED NOTES BACK");
    assert_eq!(form.fields()[1], b"alpine");
    assert_eq!(form.fields()[3], b"DRAFT DISCARDED");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Close);
}

#[test]
fn saved_favorite_and_recent_return_to_their_own_lists_without_io() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut a = Notes::new();
    successful_note_open(&mut a, b"one");
    let mut b = Notes::with_recents(a.recents());
    successful_note_open(&mut b, b"two");
    let mut form = Notes::with_recents(b.recents());
    form.key(b'r');
    form.key(0x0e);
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.key(b'p'), N::Paint);
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(Name::parse(b"one").unwrap())));
    form.reply(b"Dtext");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"RECENT NOTES      BACK");
    assert_eq!(form.fields()[1], b"one");
    form.key(b'\t');
    form.key(b'p');
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(Name::parse(b"one").unwrap())));
    form.reply(b"Dtext");
    assert_eq!(form.key(b'x'), N::Paint);
    assert!(matches!(form.key(b'\n'), N::Submit(Command::Put { .. })));
    form.reply(b"O");
    assert_eq!(form.fields()[0], b"NOTE SAVED");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"FAVORITE NOTES    BACK");
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Close);
}

#[test]
fn browse_open_by_name_retains_listing_and_input_loss_drops_origin() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    form.key(b'b');
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:abc\nf:xyz\n");
    for &key in b"fx\noabc" { assert_eq!(form.key(key), N::Paint); }
    assert!(matches!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(_))));
    form.reply(b"Dbody");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[1], b"xyz");
    assert!(matches!(form.key(b'\n'), N::Submit(terminal_fs::Command::Read(_))));
    form.reply(b"Dbody");
    assert_eq!(form.key(0), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES PAUSED");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    assert_eq!(form.key(b'\t'), N::Close);
}


#[test]
fn recent_options_show_position_and_edges_without_reading() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut initial = Notes::new();
    successful_note_open(&mut initial, b"one");
    let mut next = Notes::with_recents(initial.recents());
    successful_note_open(&mut next, b"two");
    let mut form = Notes::with_recents(next.recents());
    for &key in b"ri" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"RECENT OPTIONS");
    assert_eq!(form.fields()[1], b"two");
    assert_eq!(form.fields()[2], b"01 OF 02");
    assert_eq!(form.key(b'e'), N::Paint);
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.fields()[2], b"02 OF 02");
    for &key in b"\nh\ne" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"one");
    for &key in b"clr" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[2], b"02 OF 02");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.fields()[0], b"RECENT NOTES      BACK");
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.key(b'\n'), N::Submit(Command::Read(Name::parse(b"one").unwrap())));
}

#[test]
fn favorites_options_reorder_exact_names_and_clear_requires_confirmation() {
    use desktop_notes::{Action as N, Notes};
    let mut initial = Notes::new();
    successful_note_open(&mut initial, b"one");
    let mut form = Notes::with_recents(initial.recents());
    for &key in b"b" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.key(b'\n'), N::ListShared);
    form.reply(b"Jf:one\nf:two\nf:zero\n");
    for _ in 0..3 {
        assert_eq!(form.key(b'p'), N::Paint);
        assert_eq!(form.key(0x0e), N::Paint);
    }
    for &key in b"\tpi" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"FAVORITE OPTIONS");
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.fields()[2], b"01 OF 03");
    assert_eq!(form.key(b'l'), N::Paint);
    assert_eq!(form.fields()[3], b"ALREADY FIRST");
    assert_eq!(form.key(b'r'), N::Paint);
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.fields()[2], b"02 OF 03");
    assert_eq!(form.key(b'r'), N::Paint);
    assert_eq!(form.fields()[2], b"03 OF 03");
    assert_eq!(form.key(b'r'), N::Paint);
    assert_eq!(form.fields()[3], b"ALREADY LAST");
    assert_eq!(form.key(b'l'), N::Paint);
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.fields()[2], b"02 OF 03");
    assert_eq!(form.key(b'h'), N::Paint);
    assert_eq!(form.fields()[1], b"two");
    assert_eq!(form.key(b'c'), N::Paint);
    assert_eq!(form.fields()[0], b"CLEAR FAVORITES");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[3], b"CLEAR CANCELED");
    assert_eq!(form.fields()[1], b"two");
    for &key in b"c\t" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[2], b"01 OF 03");
    assert_eq!(form.key(b'c'), N::Paint);
    assert_eq!(form.key(0), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES PAUSED");
    for &key in b"\npi" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"two");
    for &key in b"cy" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"NO FAVORITE NOTES");
    assert_eq!(form.fields()[2], b"00 OF 00");
    for &key in b"\nheclr" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[2], b"00 OF 00");
    for &key in b"\t\tr" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"one");
    assert_eq!(form.key(b'\t'), N::Paint);
    assert_eq!(form.key(b'\t'), N::Close);
    let mut reopened = Notes::with_recents(form.recents());
    reopened.key(b'p');
    assert_eq!(reopened.fields()[1], b"NO FAVORITE NOTES");
}


#[test]
fn shelved_new_note_survives_form_close_and_consumes_only_after_success() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut form = Notes::new();
    for &key in b"ndraft\nhello\ts" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"HOME CANVAS NOTES");
    assert_eq!(form.fields()[3], b"DRAFT SHELVED");
    assert_eq!(form.key(b'\t'), N::Close);
    let mut reopened = Notes::with_recents(form.recents());
    assert_eq!(reopened.key(b's'), N::Paint);
    assert_eq!(reopened.fields()[0], b"DRAFT SHELF       BACK");
    assert_eq!(reopened.fields()[1], b"hello");
    assert_eq!(reopened.fields()[2], b"draft");
    assert_eq!(reopened.key(b'\n'), N::Paint); // Preview never reads or saves.
    for &key in b"c\n" { assert_eq!(reopened.key(key), N::Paint); }
    assert_eq!(reopened.fields()[3], b"CLEAR CANCELED");
    for &key in b"ce\t" { assert_eq!(reopened.key(key), N::Paint); }
    assert_eq!(reopened.fields()[1], b"hello");
    assert_eq!(reopened.key(b'e'), N::Paint);
    assert_eq!(reopened.fields()[0], b"NEW NOTE NAME");
    assert_eq!(reopened.fields()[1], b"draft");
    assert_eq!(reopened.key(b'\n'), N::Paint);
    assert_eq!(reopened.fields()[1], b"hello");
    let N::Submit(Command::CreateNote { name, bytes, len }) = reopened.key(b'\n') else {
        panic!("explicit create expected");
    };
    assert_eq!(name, Name::parse(b"draft").unwrap());
    assert_eq!(&bytes[..len as usize], b"hello");
    reopened.reply(b"E");
    assert_eq!(reopened.fields()[3], b"NOT SAVED DRAFT KEPT");
    for &key in b"\tds" { assert_eq!(reopened.key(key), N::Paint); }
    assert_eq!(reopened.fields()[1], b"hello"); // Failed create did not consume slot.
    for &key in b"e\n" { assert_eq!(reopened.key(key), N::Paint); }
    assert!(matches!(reopened.key(b'\n'), N::Submit(Command::CreateNote { .. })));
    reopened.reply(b"O");
    for &key in b"\ns" { assert_eq!(reopened.key(key), N::Paint); }
    assert_eq!(reopened.fields()[1], b"NO SHELVED DRAFT");
}

#[test]
fn shelved_existing_draft_resumes_as_create_only_without_stale_overwrite() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::{Command, Name};
    let mut form = Notes::new();
    for &key in b"ooriginal" { assert_eq!(form.key(key), N::Paint); }
    assert!(matches!(form.key(b'\n'), N::Submit(Command::Read(_))));
    form.reply(b"Dold");
    for &key in b"x\ts" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[3], b"DRAFT SHELVED");
    for &key in b"se" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"NEW NOTE NAME");
    assert_eq!(form.fields()[1], b"");
    assert_eq!(form.key(b'\n'), N::Paint); // A new valid name is mandatory.
    for &key in b"copy\n" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"oldx");
    let N::Submit(Command::CreateNote { name, bytes, len }) = form.key(b'\n') else {
        panic!("shelf must not replace the original");
    };
    assert_eq!(name, Name::parse(b"copy").unwrap());
    assert_eq!(&bytes[..len as usize], b"oldx");
    form.reply(b"O");
    assert_eq!(form.fields()[0], b"NOTE SAVED");
}

#[test]
fn occupied_shelf_cannot_be_silently_replaced_and_input_loss_cancels_active_confirmation() {
    use desktop_notes::{Action as N, Notes};
    let mut form = Notes::new();
    for &key in b"none\nfirst\tsntwo\nsecond\ts" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[0], b"DISCARD THIS DRAFT");
    assert_eq!(form.fields()[3], b"SHELF USED I REVIEW");
    assert_eq!(form.key(b'\n'), N::Paint);
    assert_eq!(form.fields()[1], b"second");
    for &key in b"\tds" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"first");
    assert_eq!(form.key(b'c'), N::Paint);
    assert_eq!(form.fields()[0], b"CLEAR DRAFT SHELF");
    assert_eq!(form.key(0), N::Paint);
    assert_eq!(form.fields()[0], b"NOTES PAUSED");
    for &key in b"\nscy" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields()[1], b"NO SHELVED DRAFT");
    assert_eq!(form.key(b'e'), N::Paint);
    assert_eq!(form.key(b'\n'), N::Paint);
    let mut fresh = Notes::new();
    assert_eq!(fresh.key(b's'), N::Paint);
    assert_eq!(fresh.fields()[1], b"NO SHELVED DRAFT");
}

#[test]
fn recent_recovery_restores_clear_and_removed_name_without_reading_and_is_single_use() {
    use desktop_notes::{Action as N, Notes};
    let mut first = Notes::new();
    successful_note_open(&mut first,b"one");
    let mut second=Notes::with_recents(first.recents());
    successful_note_open(&mut second,b"two");
    let mut form=Notes::with_recents(second.recents());
    for &key in b"rdiu" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"RECENT RECOVERY");
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.fields()[2],b"01 OF 02 UP DOWN");
    assert_eq!(form.key(0x10),N::Paint); // Clamp at first.
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.key(0x0e),N::Paint);
    assert_eq!(form.fields()[1],b"one");
    assert_eq!(form.fields()[2],b"02 OF 02 UP DOWN");
    assert_eq!(form.key(0x0e),N::Paint); // Clamp at last.
    assert_eq!(form.fields()[1],b"one");
    assert_eq!(form.key(b'\n'),N::Paint);
    assert_eq!(form.key(b'u'),N::Paint);
    assert_eq!(form.fields()[3],b"HISTORY RESTORED");
    assert_eq!(form.fields()[1],b"two");
    form.key(b'u');assert_eq!(form.fields()[1],b"NO LIST RECOVERY");
    for &key in b"\t\tcyiu" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.key(b'\t'),N::Paint);
    for &key in b"uu" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[3],b"HISTORY RESTORED");
    assert_eq!(form.fields()[2],b"01 OF 02");
}

#[test]
fn favorite_recovery_is_independent_and_cancels_or_forgets_without_storage() {
    use desktop_notes::{Action as N, Notes};
    let mut first=Notes::new();successful_note_open(&mut first,b"one");
    let mut second=Notes::with_recents(first.recents());successful_note_open(&mut second,b"two");
    let mut form=Notes::with_recents(second.recents());
    for &key in b"rp" { assert_eq!(form.key(key),N::Paint); }
    form.key(0x0e); form.key(b'p'); // pins two, one
    for &key in b"d\tpi" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"two");
    for &key in b"ru" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"FAVORITE RECOVERY");
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.fields()[2],b"01 OF 02 UP DOWN");
    assert_eq!(form.key(b'e'),N::Paint);
    assert_eq!(form.fields()[1],b"one");
    assert_eq!(form.fields()[2],b"02 OF 02 UP DOWN");
    assert_eq!(form.key(b'h'),N::Paint);
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.key(b'e'),N::Paint); // Cancel from a different preview cursor.
    assert_eq!(form.key(b'\t'),N::Paint);
    assert_eq!(form.key(b'u'),N::Paint);
    assert_eq!(form.fields()[1],b"two");
    for &key in b"\tuu" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[3],b"PINS RESTORED");
    assert_eq!(form.fields()[2],b"01 OF 02");
    for &key in b"cyu" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.key(b'x'),N::Paint);
    assert_eq!(form.fields()[3],b"RECOVERY FORGOTTEN");
    assert_eq!(form.key(b'u'),N::Paint); assert_eq!(form.fields()[1],b"NO LIST RECOVERY");
    for &key in b"\t\t\triuu" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[3],b"HISTORY RESTORED");
    assert_eq!(form.fields()[1],b"one");
}

#[test]
fn new_successful_note_open_invalidates_history_recovery_but_not_pin_recovery() {
    use desktop_notes::{Action as N, Notes};
    let mut first=Notes::new();successful_note_open(&mut first,b"one");
    let mut form=Notes::with_recents(first.recents());
    for &key in b"rpd\t\t" { assert!(matches!(form.key(key),N::Paint|N::Close)); }
    let mut next=Notes::with_recents(form.recents());
    successful_note_open(&mut next,b"new");
    let mut reopen=Notes::with_recents(next.recents());
    for &key in b"riu" { assert_eq!(reopen.key(key),N::Paint); }
    assert_eq!(reopen.fields()[1],b"NO LIST RECOVERY");
    for &key in b"\t\t\tpiu" { assert_eq!(reopen.key(key),N::Paint); }
    assert_eq!(reopen.fields()[1],b"EMPTY LIST");
    assert_eq!(reopen.key(b'u'),N::Paint);
    assert_eq!(reopen.fields()[3],b"PINS RESTORED");
    assert_eq!(reopen.fields()[2],b"00 OF 00");
}

#[test]
fn recent_recovery_preview_visits_all_four_names_and_preserves_saved_selection() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();
    for name in [b"one".as_slice(),b"two",b"three",b"four"] {
        successful_note_open(&mut form,name);
        form=Notes::with_recents(form.recents());
    }
    for key in [b'r',0x0e,0x0e,b'c',b'y',b'i',b'u'] {
        assert_eq!(form.key(key),N::Paint);
    }
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.fields()[2],b"03 OF 04 UP DOWN");
    for (key,name,pos) in [
        (b'h',b"four".as_slice(),b"01 OF 04 UP DOWN".as_slice()),
        (0x0e,b"three",b"02 OF 04 UP DOWN"),
        (0x0e,b"two",b"03 OF 04 UP DOWN"),
        (b'e',b"one",b"04 OF 04 UP DOWN"),
        (0x0e,b"one",b"04 OF 04 UP DOWN"),
    ] {
        assert_eq!(form.key(key),N::Paint);
        assert_eq!(form.fields()[1],name);
        assert_eq!(form.fields()[2],pos);
        assert_eq!(form.key(b'\n'),N::Paint);
    }
    assert_eq!(form.key(b'u'),N::Paint);
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.fields()[2],b"03 OF 04");
    assert_eq!(form.fields()[3],b"HISTORY RESTORED");
}

#[test]
fn desktop_history_search_navigation_and_explicit_staging_are_local(){
 let mut e=terminal_line::DeskEditor::new();
 assert_eq!(desk_enter(&mut e,b"cat"),Action::Read);
 assert_eq!(desk_enter(&mut e,b"stat"),Action::Stat);
 assert!(matches!(desk_enter(&mut e,b"cat readme"),Action::Filesystem(terminal_fs::Command::Read(_))));
 response(&mut e,b"history find AT",b"cat readme");
 response(&mut e,b"history next",b"stat");
 response(&mut e,b"history next",b"cat");
 response(&mut e,b"history next",b"NO OLDER MATCH");
 response(&mut e,b"history show",b"cat");
 response(&mut e,b"history back",b"stat");
 response(&mut e,b"history back",b"cat readme");
 response(&mut e,b"history back",b"NO NEWER MATCH");
 response(&mut e,b"history newest",b"cat readme");
 assert_eq!(desk_enter(&mut e,b"history load"),Action::Changed);
 desk_display(&e,b"> cat readme");
 assert_eq!(e.feed(b'\t'),Action::Leave);
 response(&mut e,b"history",b"READ HISTORY: 3");
 response(&mut e,b"history reset",b"HISTORY SEARCH RESET");
 response(&mut e,b"history load",b"NO HISTORY SELECTION");
 response(&mut e,b"history back",b"NO HISTORY QUERY");
 response(&mut e,b"history load 6",b"NO HISTORY SELECTION");
 response(&mut e,b"history load 0",b"USE HISTORY LOAD 1-6");
 assert_eq!(desk_enter(&mut e,b"history load 2"),Action::Changed);
 desk_display(&e,b"> stat");
 assert_eq!(e.feed(b'\n'),Action::Stat);
 response(&mut e,b"history last",b"stat");
}

#[test]
fn desktop_history_drop_undo_is_single_use_and_never_recovers_cleared_history(){
 let mut e=terminal_line::DeskEditor::new();
 desk_enter(&mut e,b"cat");desk_enter(&mut e,b"ls");desk_enter(&mut e,b"stat");
 response(&mut e,b"draft save private",b"DRAFT SAVED");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 assert_eq!(desk_enter(&mut e,b"ls"),Action::List); // duplicate preserves recovery.
 response(&mut e,b"history undo",b"HISTORY DROP UNDONE");
 response(&mut e,b"history 3",b"stat");
 response(&mut e,b"history undo",b"NO HISTORY UNDO");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 response(&mut e,b"history undo",b"HISTORY DROP UNDONE");
 response(&mut e,b"history last",b"ls");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 assert_eq!(desk_enter(&mut e,b"stat"),Action::Stat); // distinct read expires recovery.
 response(&mut e,b"history undo",b"NO HISTORY UNDO");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 response(&mut e,b"history forget",b"HISTORY UNDO FORGOTTEN");
 response(&mut e,b"history undo",b"NO HISTORY UNDO");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 response(&mut e,b"history clear",b"HISTORY CLEARED");
 response(&mut e,b"history undo",b"NO HISTORY UNDO");
 response(&mut e,b"history",b"READ HISTORY: 0");
 response(&mut e,b"draft show",b"private");
}

#[test]
fn desktop_history_staging_and_undo_cannot_recover_poisoned_input(){
 let mut e=terminal_line::DeskEditor::new();
 desk_enter(&mut e,b"cat");desk_enter(&mut e,b"stat");
 response(&mut e,b"history drop",b"LATEST ENTRY REMOVED");
 response(&mut e,b"history find cat",b"cat");
 e.feed(0);
 assert_eq!(desk_enter(&mut e,b"history load"),Action::Invalid);
 desk_display(&e,b"> ");
 e.feed(0);
 assert_eq!(desk_enter(&mut e,b"history undo"),Action::Invalid);
 response(&mut e,b"history undo",b"HISTORY DROP UNDONE");
 response(&mut e,b"history load",b"NO HISTORY SELECTION");
}

#[test]
fn guide_scope_combines_with_query_and_keeps_safe_selection(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help scope".as_slice(),b"GUIDE READ CHANGE ANY".as_slice()),
  (b"guide read",b"cat"),(b"guide count",b"GUIDE MATCHES 4"),
  (b"guide last",b"stat"),(b"guide pos",b"GUIDE 04 OF 04"),
  (b"guide any",b"stat"),(b"guide pos",b"GUIDE 04 OF 12"),
  (b"guide find file",b"cat readme"),(b"guide query",b"file"),
  (b"guide read",b"cat readme"),(b"guide count",b"GUIDE MATCHES 2"),
  (b"guide last",b"ls"),(b"guide change",b"touch note"),
  (b"guide scope",b"CHANGE EXAMPLES ONLY"),(b"guide kind",b"REFERENCE ONLY"),
  (b"guide load",b"READ EXAMPLES ONLY"),(b"guide pin",b"READ EXAMPLES ONLY"),
  (b"guide find absent",b"NO GUIDE MATCH"),(b"guide pos",b"GUIDE 00 OF 00"),
  (b"guide first",b"NO GUIDE MATCH"),(b"guide last",b"NO GUIDE MATCH"),
  (b"guide all",b"cat"),(b"guide scope",b"ALL EXAMPLES"),
  (b"guide query",b"NO GUIDE QUERY"),(b"guide kind",b"READ ONLY EXAMPLE"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn guide_undo_restores_exact_rules_selection_and_does_not_change_pin_or_draft(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"guide read".as_slice(),b"cat".as_slice()),
  (b"guide last",b"stat"),(b"guide pin",b"EXAMPLE PINNED"),
  (b"draft save cat",b"DRAFT SAVED"),(b"guide change",b"write text"),
  (b"guide change",b"write text"),(b"guide last",b"edit note 0=x"),
  (b"guide undo",b"GUIDE SEARCH RESTORED"),(b"guide scope",b"READ EXAMPLES ONLY"),
  (b"guide show",b"stat"),(b"guide pos",b"GUIDE 04 OF 04"),
  (b"guide undo",b"NO GUIDE RECOVERY"),(b"guide pinned",b"stat"),
  (b"draft show",b"cat"),(b"guide find zzzz",b"NO GUIDE MATCH"),
  (b"guide undo",b"GUIDE SEARCH RESTORED"),(b"guide show",b"stat"),
  (b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn guide_rules_max_query_and_cancelled_or_poisoned_input_are_safe(){
 let mut e=terminal_line::DeskEditor::new();
 response(&mut e,b"guide read",b"cat");
 response(&mut e,b"guide find 123456789012345678901",b"NO GUIDE MATCH");
 response(&mut e,b"guide query",b"123456789012345678901");
 assert_eq!(e.feed(0),Action::Invalid);
 assert_eq!(desk_enter(&mut e,b"guide undo"),Action::Invalid);
 response(&mut e,b"guide query",b"123456789012345678901");
 response(&mut e,b"guide undo",b"GUIDE SEARCH RESTORED");
 response(&mut e,b"guide show",b"cat");
 assert_eq!(desk_enter(&mut e,b"guide load"),Action::Changed);
 desk_display(&e,b"> cat");
 assert_eq!(e.feed(b'\t'),Action::Leave);
 response(&mut e,b"history",b"READ HISTORY: 0");
}

#[test]
fn guide_pick_selects_rank_not_catalog_index_and_rejects_invalid_input(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"guide all".as_slice(),b"cat".as_slice()),
  (b"guide pick 12",b"edit note 0=x"),(b"guide pos",b"GUIDE 12 OF 12"),
  (b"guide pick 0",b"USE GUIDE PICK 1-12"),(b"guide pick 13",b"USE GUIDE PICK 1-12"),
  (b"guide pick 01",b"USE GUIDE PICK 1-12"),(b"guide show",b"edit note 0=x"),
  (b"guide read",b"cat"),(b"guide find file",b"cat readme"),
  (b"guide pick 2",b"ls"),(b"guide pos",b"GUIDE 02 OF 02"),
  (b"guide pick 3",b"NO SUCH GUIDE RESULT"),(b"guide show",b"ls"),
  (b"guide clear",b"ls"),(b"guide pos",b"GUIDE 03 OF 04"),
  (b"guide undo",b"GUIDE SEARCH RESTORED"),(b"guide query",b"file"),
  (b"guide pos",b"GUIDE 02 OF 02"),(b"history",b"READ HISTORY: 0"),
 ]{response(&mut e,input,expected);}
}

#[test]
fn guide_recovery_forget_does_not_change_active_rules_or_pinned_example(){
 let mut e=terminal_line::DeskEditor::new();
 response(&mut e,b"guide all",b"cat");
 response(&mut e,b"guide pin",b"EXAMPLE PINNED");
 response(&mut e,b"guide change",b"write text");
 response(&mut e,b"guide forget",b"GUIDE RECOVERY CLEARED");
 response(&mut e,b"guide undo",b"NO GUIDE RECOVERY");
 response(&mut e,b"guide scope",b"CHANGE EXAMPLES ONLY");
 response(&mut e,b"guide pinned",b"cat");
 response(&mut e,b"guide pinprev",b"NO PRIOR PIN");
 response(&mut e,b"guide pinforget",b"PIN RECOVERY CLEARED");
 response(&mut e,b"guide pinundo",b"NO PIN RECOVERY");
 response(&mut e,b"guide pinned",b"cat");
}

#[test]
fn guide_pin_recovery_is_independent_single_use_and_stages_only_reads(){
 let mut e=terminal_line::DeskEditor::new();
 for (input,expected) in [
  (b"help pinundo".as_slice(),b"GUIDE PINPREV PINUNDO".as_slice()),
  (b"help pinforget",b"GUIDE PINFORGET"),(b"guide pinprev",b"NO PIN RECOVERY"),
  (b"guide read",b"cat"),(b"guide pin",b"EXAMPLE PINNED"),
  (b"guide pick 4",b"stat"),(b"guide pin",b"EXAMPLE PINNED"),
  (b"guide pin",b"ALREADY PINNED"),(b"guide pinprev",b"cat"),
  (b"guide change",b"write text"),(b"guide pin",b"READ EXAMPLES ONLY"),
  (b"guide pinundo",b"GUIDE PIN RESTORED"),(b"guide pinned",b"cat"),
  (b"guide pinundo",b"NO PIN RECOVERY"),(b"guide show",b"write text"),
  (b"guide unpin",b"EXAMPLE UNPINNED"),(b"guide unpin",b"NO PINNED EXAMPLE"),
  (b"guide pinprev",b"cat"),(b"guide pinundo",b"GUIDE PIN RESTORED"),
 ]{response(&mut e,input,expected);}
 assert_eq!(desk_enter(&mut e,b"guide use"),Action::Changed);
 desk_display(&e,b"> cat");
 assert_eq!(e.feed(b'\t'),Action::Leave);
 response(&mut e,b"history",b"READ HISTORY: 0");
 let mut fresh=terminal_line::DeskEditor::new();
 response(&mut fresh,b"guide pinprev",b"NO PIN RECOVERY");
}

#[test]
fn draft_history_preview_and_explicit_apply_never_submit_a_note() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();
    for &key in b"nreview\nabc" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.key(0x0e),N::Paint);
    for &key in b"hiX\tjd\n" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"UNDO DRAFT DIFFERENCE");
    for key in [b'i', b'e', b'\n'] { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"HISTORY DIFF INSPECT");
    assert_eq!(form.key(b'\t'),N::Paint);
    for &key in b"\t\t" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"Xabc");
    for &key in b"j\n" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"abc");
    for &key in b"jy\n\n" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"Xabc");
    let N::Submit(terminal_fs::Command::CreateNote {bytes,len,..})=form.key(b'\n') else {panic!("physical form Enter is required");};
    assert_eq!(&bytes[..usize::from(len)],b"Xabc");
}

#[test]
fn input_loss_quarantines_draft_history_comparison() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();
    for &key in b"nreview\nabc" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.key(0x0e),N::Paint);
    for &key in b"hiX\tjd" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"UNDO DRAFT DIFFERENCE");
    assert_eq!(form.key(b'i'),N::Paint);
    assert_eq!(form.fields()[0],b"HISTORY DIFF INSPECT");
    assert_eq!(form.key(0),N::Paint);
    assert_eq!(form.fields()[0],b"NOTES PAUSED");
    assert_eq!(form.key(b'\n'),N::Paint);
    assert_eq!(form.fields()[0],b"HOME CANVAS NOTES");
}

#[test]
fn occupied_draft_shelf_reviews_both_and_requires_separate_replace_confirmation() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();
    for &key in b"none\nfirst\tsntwo\nsecond\tsi" { assert_eq!(form.key(key), N::Paint); }
    assert_eq!(form.fields(), [b"CURRENT DRAFT SHELF".as_slice(), b"first", b"one", b"UP DOWN R REPLACE"]);
    for &key in b"\ny" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"first");
    assert_eq!(form.key(0x0e),N::Paint);
    assert_eq!(form.fields()[0],b"INCOMING DRAFT");
    assert_eq!(form.fields()[1],b"second");
    assert_eq!(form.fields()[2],b"two");
    for &key in b"r\n" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"INCOMING DRAFT");
    assert_eq!(form.key(b'\t'),N::Paint);
    assert_eq!(form.key(b'\n'),N::Paint);
    assert_eq!(form.fields()[1],b"second");
    for &key in b"\tsiry" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[3],b"DRAFT SHELVED");
    for &key in b"sc" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"CLEAR DRAFT SHELF");
    assert_eq!(form.fields()[1],b"second");
    assert_eq!(form.fields()[2],b"two");
    assert_eq!(form.key(b'\n'),N::Paint); // clear canceled
    assert_eq!(form.fields()[1],b"second");
    assert_eq!(form.key(b'e'),N::Paint);
    assert_eq!(form.fields()[1],b"two");
    assert_eq!(form.key(b'\n'),N::Paint);
    assert_eq!(form.fields()[1],b"second");
}

#[test]
fn shelf_replace_input_loss_preserves_old_and_existing_note_remains_create_only() {
    use desktop_notes::{Action as N, Notes};
    use terminal_fs::Command;
    let mut form=Notes::new();
    for &key in b"none\nfirst\tsntwo\nsecond\tsir" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"REPLACE DRAFT SHELF");
    assert_eq!(form.key(0),N::Paint);
    for &key in b"\nso" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"first");
    for &key in b"\toold" { assert_eq!(form.key(key),N::Paint); }
    assert!(matches!(form.key(b'\n'),N::Submit(Command::Read(_))));
    form.reply(b"Dtext");
    for &key in b"x\tsiryse" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"NEW NOTE NAME");
    assert_eq!(form.fields()[1],b""); // Never reuse original saved name.
    for &key in b"copy\n" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"textx");
    assert!(matches!(form.key(b'\n'),N::Submit(Command::CreateNote{..})));
    form.reply(b"E");
    for &key in b"\tds" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"textx");
}

#[test]
fn empty_or_poisoned_draft_cannot_enter_shelf_replacement_review() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();
    for &key in b"none\nfirst\tsntwo\n\tsiry" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"DISCARD THIS DRAFT");
    assert_eq!(form.fields()[3],b"CORRECT DRAFT FIRST");
    for &key in b"ds" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"first");
    for &key in b"\tntwo\n" { assert_eq!(form.key(key),N::Paint); }
    for _ in 0..=terminal_fs::MAX_DATA { assert_eq!(form.key(b'x'),N::Paint); }
    for &key in b"\tsiry" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[0],b"DISCARD THIS DRAFT");
    assert_eq!(form.fields()[3],b"CORRECT DRAFT FIRST");
    for &key in b"ds" { assert_eq!(form.key(key),N::Paint); }
    assert_eq!(form.fields()[1],b"first");
}

#[test]
fn browse_prior_preview_restores_exact_name_rules_and_count_without_reading() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();form.key(b'b');assert_eq!(form.key(b'\n'),N::ListShared);
    form.reply(b"Jf:alpha\nf:alpine\nf:beta\n");
    for &k in b"fal\nismqcp" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.fields()[0],b"PRIOR BROWSE RULES");
    assert_eq!(form.fields()[1],b"al");
    assert_eq!(form.fields()[2],b"PREFIX Z TO A");
    assert_eq!(form.key(b'\n'),N::Paint);
    assert_eq!(form.key(b'd'),N::Paint);
    assert_eq!(form.fields()[0],b"BROWSE RESTORE TARGET");
    assert_eq!(form.fields()[1],b"alpha");
    assert_eq!(form.fields()[2],b"02 OF 02");
    assert_eq!(form.key(b'\n'),N::Paint);
    assert_eq!(form.key(b'\t'),N::Paint);
    assert_eq!(form.fields()[1],b"NO NAME FILTER");
    for &k in b"pdu" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.fields()[1],b"al");
    assert_eq!(form.fields()[2],b"PREFIX Z TO A");
    assert_eq!(form.key(b'p'),N::Paint);
    assert_eq!(form.fields()[3],b"NO PRIOR RULES");
    for &k in b"\t\t" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.fields()[1],b"alpha");
}

#[test]
fn prior_browse_preview_reconciles_removed_name_and_forget_leaves_live_rules() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();form.key(b'b');assert_eq!(form.key(b'\n'),N::ListShared);
    form.reply(b"Jf:alpha\nf:beta\nf:readme\n");
    for &k in b"fa\nism\tr" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.key(b'\n'),N::ListShared);
    form.reply(b"Jf:readme\nf:beta\n");
    for &k in b"iqpd" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.fields()[1],b"readme"); // Contains + descending selects first current match.
    assert_eq!(form.fields()[2],b"01 OF 02");
    assert_eq!(form.key(b'x'),N::Paint);
    assert_eq!(form.fields()[1],b"a");
    assert_eq!(form.fields()[2],b"PREFIX Z TO A");
    assert_eq!(form.key(b'u'),N::Paint);
    assert_eq!(form.fields()[3],b"NO PRIOR RULES");
    for &k in b"\t\t" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.fields()[1],b"NO MATCHING FILES");
    assert_eq!(form.key(b'\n'),N::Paint);
}

#[test]
fn prior_browse_preview_no_matches_and_input_loss_never_reads_or_restores() {
    use desktop_notes::{Action as N, Notes};
    let mut form=Notes::new();form.key(b'b');assert_eq!(form.key(b'\n'),N::ListShared);
    form.reply(b"Jf:alpha\nf:beta\n");
    for &k in b"fzz\niqcpd" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.fields()[1],b"NO MATCHING FILES");
    assert_eq!(form.fields()[2],b"00 OF 00");
    assert_eq!(form.key(0),N::Paint);
    assert_eq!(form.fields()[0],b"NOTES PAUSED");
    for &k in b"\nb" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.key(b'\n'),N::ListShared);
    form.reply(b"Jf:alpha\n");
    for &k in b"iqp" { assert_eq!(form.key(k),N::Paint); }
    assert_eq!(form.fields()[3],b"NO PRIOR RULES");
}

#[test]
fn named_text_read_classification_does_not_truncate_or_infer_denied_content() {
    use terminal_fs::named_text_reply;
    let text=[b'a';72];let mut wire=[0;21];
    assert_eq!(named_text_reply(&text,0,&mut wire),b"D");
    assert_eq!(named_text_reply(&text,20,&mut wire),b"Daaaaaaaaaaaaaaaaaaaa");
    for n in 21..=72 { assert_eq!(named_text_reply(&text,n,&mut wire),b"XL"); }
    for n in [73,u64::MAX] { assert_eq!(named_text_reply(&text,n,&mut wire),b"E"); }
    assert_eq!(named_text_reply(&text[..2],3,&mut wire),b"E");
    assert_eq!(named_text_reply(b"LINE\n",5,&mut wire),b"XB");
    assert_eq!(named_text_reply(b"\0",1,&mut wire),b"XB");
    assert_eq!(named_text_reply(b"a ",2,&mut wire),b"Da ");
}

#[test]
fn notes_failed_handoff_guides_read_only_reader_and_preserves_exact_name() {
    use desktop_notes::{Action as N, Notes, Recents};
    use terminal_fs::{Command, Name};
    let name=Name::parse(b"long.note").unwrap();
    for (reply,status) in [(b"XL".as_slice(),b"FILE OVER 20 BYTES".as_slice()),
                           (b"XB",b"NOT PLAIN TEXT"),(b"E",b"UNREADABLE OR NOT TEXT"),
                           (b"XLunexpected",b"UNREADABLE OR NOT TEXT")]{
        let mut form=Notes::from_files(Recents::new(),name).unwrap();
        assert_eq!(form.key(b'\n'),N::Submit(Command::Read(name)));
        form.reply(reply);
        assert_eq!(form.fields()[1],name.as_bytes());
        assert_eq!(form.fields()[2],b"TAB THEN O READER");
        assert_eq!(form.fields()[3],status);
        // Only a fresh physical Enter retries the exact previous request.
        assert_eq!(form.key(b'x'),N::Paint);
        assert_eq!(form.key(b'\n'),N::Submit(Command::Read(name)));
        form.reply(reply);
        assert_eq!(form.key(b'\t'),N::Close);
    }
}

#[test]
fn notes_menu_pointer_only_navigates_currently_visible_menu_without_dispatch(){
    use desktop_notes::{Notes,Action as N};
    for (key,heading) in [(b'n',b"NEW NOTE NAME".as_slice()),(b'o',b"OPEN NOTE NAME"),
                          (b'b',b"BROWSE SHARED FILES"),(b's',b"DRAFT SHELF       BACK"),
                          (b'r',b"RECENT NOTES      BACK"),(b'p',b"FAVORITE NOTES    BACK"),(b'h',b"NOTES HELP 1 OF 6 BACK")]{
        let mut form=Notes::new();
        assert!(form.menu_pointer(key));assert_eq!(form.fields()[0],heading);
        let fields=form.fields().map(|v|v.to_vec());
        for other in b"nobsrph\n"{
            if key==b'h'&&matches!(*other,b'n'|b'o'){continue;}
            assert!(!form.menu_pointer(*other));
        }
        assert_eq!(form.fields().map(|v|v.to_vec()),fields);
    }
    let mut form=Notes::new();
    for key in [b'\n',b'\t',b'q',b'x',0]{assert!(!form.menu_pointer(key));}
    assert_eq!(form.key(b'n'),N::Paint);assert_eq!(form.key(b'a'),N::Paint);
    let draft=form.fields().map(|v|v.to_vec());
    assert!(!form.menu_pointer(b'o'));assert_eq!(form.fields().map(|v|v.to_vec()),draft);
    assert_eq!(form.key(b'\t'),N::Paint);
    assert_eq!(form.key(b'd'),N::Paint);
    assert_eq!(form.fields()[0],b"HOME CANVAS NOTES");assert_eq!(form.fields()[3],b"DRAFT DISCARDED");
    assert!(!form.menu_pointer(b'n')); // the entry hint is not currently painted
    assert!(form.menu_pointer(b'r'));  // this menu label is still visible
}

#[test]
fn notes_visible_back_only_returns_from_local_read_only_submenus(){
    use desktop_notes::{Notes,Action as N};
    for key in b"hsrp"{
        let mut n=Notes::new();assert!(n.menu_pointer(*key));
        assert_eq!(&n.fields()[0][18..],b"BACK");
        assert!(n.menu_pointer(b'\t'));assert_eq!(n.fields()[0],b"HOME CANVAS NOTES");
        assert!(!n.menu_pointer(b'\t'));
    }
    let mut n=Notes::new();assert!(n.menu_pointer(b'b'));
    assert_eq!(n.key(b'\n'),N::ListShared);
    n.reply(b"Jf:a\n");
    assert_eq!(&n.fields()[0][18..],b"BACK");
    assert!(n.menu_pointer(b'\t'));assert_eq!(n.fields()[0],b"HOME CANVAS NOTES");
    // An active draft neither paints the back button nor intercepts its lane.
    n.key(b'n');n.key(b'a');n.key(b'\n');n.key(b'x');
    let before=n.fields().map(|x|x.to_vec());
    assert!(!n.menu_pointer(b'\t'));assert_eq!(n.fields().map(|x|x.to_vec()),before);
}

#[test]
fn notes_explicit_pointer_close_only_closes_the_visible_main_menu_and_preserves_recents(){
    use desktop_notes::{Notes,Action as N};
    let mut source=Notes::new();
    successful_note_open(&mut source,b"readme");
    assert!(!source.menu_close_from_pointer());
    let recents=source.recents();
    let mut form=Notes::with_recents(recents);
    assert!(form.menu_close_from_pointer());
    let mut form=Notes::with_recents(form.recents());
    assert!(form.menu_pointer(b'r'));assert_eq!(form.fields()[1],b"readme");
    assert!(!form.menu_close_from_pointer());assert!(form.menu_pointer(b'\t'));
    assert!(form.menu_pointer(b'n'));
    form.key(b'a');form.key(b'\n');form.key(b'x');
    let before=form.fields().map(|v|v.to_vec());
    assert!(!form.menu_close_from_pointer());
    assert_eq!(form.fields().map(|v|v.to_vec()),before);
    assert_eq!(form.key(b'\t'),N::Paint);
    assert!(!form.menu_close_from_pointer()); // even during discard review
}


#[test]
fn notes_help_pointer_prev_next_stays_local_and_saturates(){
    use desktop_notes::{Notes,Action as N};
    let mut note=Notes::new();
    successful_note_open(&mut note,b"readme");
    let mut form=Notes::with_recents(note.recents());
    assert!(form.menu_pointer(b'h'));
    assert_eq!(form.fields()[3],b"PREV  NEXT   1-6 KEYS");
    assert!(form.menu_pointer(b'n'));
    assert_eq!(form.fields()[0],b"NOTES HELP 1 OF 6 BACK");
    for _ in 0..7{assert!(form.menu_pointer(b'o'));}
    assert_eq!(form.fields()[0],b"NOTES HELP 6 OF 6 BACK");
    let before=form.fields().map(|v|v.to_vec());
    for key in [b'b',b'r',b'p',b's',b'h',b'\n',b'1']{
        assert!(!form.menu_pointer(key));
    }
    assert_eq!(form.fields().map(|v|v.to_vec()),before);
    assert!(form.menu_pointer(b'n'));
    assert_eq!(form.fields()[0],b"NOTES HELP 5 OF 6 BACK");
    assert_eq!(form.key(b'2'),N::Paint);
    assert!(form.menu_pointer(b'\t'));
    assert!(form.menu_pointer(b'r'));
    assert_eq!(form.fields()[1],b"readme");
}


#[test]
fn notes_browse_pointer_filter_and_clear_follow_visible_context_only(){
    use desktop_notes::{Notes,Action as N};
    let mut n=Notes::new();n.key(b'b');
    for key in [b'r',b'p']{assert!(!n.menu_pointer(key));}
    assert_eq!(n.key(b'\n'),N::ListShared);
    assert!(!n.menu_pointer(b'r'));
    n.reply(b"Jf:alpha\nf:beta\n");
    assert_eq!(n.fields()[1],b"alpha");
    assert!(n.menu_pointer(b'r'));
    assert_eq!(n.fields()[0],b"FILTER NOTE NAMES");
    for key in [b'r',b'p',b'\n']{assert!(!n.menu_pointer(key));}
    assert_eq!(n.key(b'z'),N::Paint);
    assert_eq!(n.key(b'\n'),N::Paint);
    assert_eq!(n.fields()[1],b"NO MATCHING FILES");
    assert_eq!(n.fields()[2],b"C CLEAR  F FILTER");
    assert!(n.menu_pointer(b'p'));
    assert_eq!(n.fields()[0],b"FILTER NOTE NAMES");
    assert_eq!(n.fields()[1],b"z");
    assert_eq!(n.key(b'\t'),N::Paint);
    assert_eq!(n.fields()[1],b"NO MATCHING FILES");
    assert!(n.menu_pointer(b'r'));
    assert_eq!(n.fields()[1],b"alpha");
    assert!(!n.menu_pointer(b'p'));
    assert_eq!(n.key(b'r'),N::Paint);
    assert_eq!(n.key(b'\n'),N::ListShared);
    n.reply(b"J");
    assert_eq!(n.fields()[1],b"NO BROWSABLE FILES");
    assert!(!n.menu_pointer(b'r'));assert!(!n.menu_pointer(b'p'));
}


#[path="../src/ui/notes/long_document/mod.rs"]
mod long_document;

#[test]
fn longer_document_request_still_requires_one_authenticated_enter_exchange(){
    use notes_input_broker::{Decision,Exchange};
    use long_document::{Name,Request,Body,encode,decode};
    let name=Name::parse(b"doc").unwrap();
    let body=Body::parse(b"abcdefghijklmnopqrst\nsecond line here   ").unwrap();
    for request in [Request::Read(name),Request::Create(name,body),Request::Replace(name,body)]{
        let packet=encode(request).unwrap();
        assert_eq!(decode(&packet),Some(request));
        for key in [b'n',b'o',b'x',b'\t',0x0e,0]{
            let mut transaction=Exchange::new(key,false);
            assert_eq!(transaction.observe(&packet),Ok(Decision::Denied));
            assert_eq!(transaction.observe(&packet),Err(()));
        }
        let mut begin=Exchange::new(b'\n',true);
        assert_eq!(begin.observe(&packet),Ok(Decision::Denied));
        let mut authorized=Exchange::new(b'\n',false);
        assert_eq!(authorized.observe(&packet),Ok(Decision::Dispatch));
        assert_eq!(authorized.observe(&packet),Err(()));
        assert_eq!(authorized.observe(b"A"),Ok(Decision::Complete(true)));
        assert_eq!(authorized.observe(&packet),Err(()));
    }
}


#[test]
fn native_notes_long_document_route_preserves_legacy_enter_and_requires_exact_confirmation(){
    use desktop_notes::{Notes,Action as N};
    use long_document::{Name,Body,Request,ReadReply,receipt::MutationReceipt};
    let name=Name::parse(b"longdoc").unwrap();
    let full=b"abcdefghijklmnopqrst\nsecond line here   ";
    let mut f=Notes::new();
    for &b in b"nlongdoc"{assert_eq!(f.key(b),N::Paint);}
    assert_eq!(f.fields()[3],b"ENTER SHORT DOWN LONG");
    assert_eq!(f.key(0x0e),N::Paint);
    assert_eq!(f.fields()[0],b"EDIT longdoc C01");
    for &b in full{
        assert_eq!(f.key(if b==b'\n'{0x0e}else{b}),N::Paint);
    }
    assert_eq!(f.fields()[1],b" abcdefghijklmnopqrst");
    assert_eq!(f.fields()[2],b">second line here   ");
    assert!(!f.menu_pointer(b'n'));assert!(!f.menu_close_from_pointer());
    assert_eq!(f.key(b'\n'),N::Paint);assert_eq!(f.fields()[0],b"SAVE longdoc");
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.fields()[0],b"EDIT longdoc C20");
    assert_eq!(f.key(b'\n'),N::Paint);
    let request=Request::Create(name,Body::parse(full).unwrap());
    assert_eq!(f.key(b'\n'),N::LongSubmit(request));
    assert_eq!(f.key(b'\n'),N::Paint);
    f.reply_long(&MutationReceipt::new(request,true).unwrap().encode());
    assert_eq!(f.fields()[0],b"SAVED longdoc");
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.fields()[0],b"HOME CANVAS NOTES");
    for &b in b"olongdoc"{assert_eq!(f.key(b),N::Paint);}
    assert_eq!(f.key(0x0e),N::Paint);assert_eq!(f.fields()[0],b"OPEN LONG NOTE");
    assert_eq!(f.key(b'\n'),N::LongSubmit(Request::Read(name)));
    f.reply_long(&ReadReply::Text(Body::parse(full).unwrap()).encode());
    assert_eq!(f.fields()[0],b"EDIT longdoc C01");
    assert_eq!(f.fields()[1],b">abcdefghijklmnopqrst");
    assert_eq!(f.fields()[2],b" second line here   ");
    assert_eq!(f.key(b'\n'),N::Paint);assert_eq!(f.fields()[3],b"NO CHANGES TO SAVE");
    assert_eq!(f.key(b'\t'),N::Paint);
    assert_eq!(f.key(b'r'),N::Paint);assert_eq!(f.fields()[1],b"longdoc");
}

#[test]
fn longer_note_open_rejects_unsupported_data_and_lost_input_never_submits(){
    use desktop_notes::{Notes,Action as N};
    use long_document::{Name,Request,ReadReply};
    let mut f=Notes::new();f.key(b'o');f.key(b'a');
    assert_eq!(f.key(0x0e),N::Paint);
    assert_eq!(f.key(b'\n'),N::LongSubmit(Request::Read(Name::parse(b"a").unwrap())));
    f.reply_long(&ReadReply::TooLong.encode());assert_eq!(f.fields()[3],b"FILE OVER 40 BYTES");
    assert_eq!(f.key(b'\n'),N::LongSubmit(Request::Read(Name::parse(b"a").unwrap())));
    f.reply_long(&ReadReply::Unsupported.encode());assert_eq!(f.fields()[3],b"NOT SUPPORTED TEXT");
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.fields()[0],b"OPEN NOTE NAME");
    assert_eq!(f.key(b'\t'),N::Close);
    let mut f=Notes::new();for &b in b"na"{f.key(b);}
    assert_eq!(f.key(0x0e),N::Paint);f.key(b'x');
    assert_eq!(f.key(0),N::Paint);assert_eq!(f.fields()[0],b"NOTES PAUSED");
    assert_eq!(f.key(b'\n'),N::Paint);assert_eq!(f.fields()[0],b"HOME CANVAS NOTES");
}


#[test]
fn files_to_longer_note_keeps_exact_name_and_requires_physical_tab_for_return(){
    use desktop_notes::{Notes,Recents,Action as N};
    use long_document::{Name,Request,ReadReply,Body};
    let name=Name::parse(b"longnote").unwrap();
    let body=Body::parse(b"abcdefghijklmnopqrstuvwxyza").unwrap();
    let mut f=Notes::from_files(Recents::new(),name).unwrap();
    assert_eq!(f.fields()[3],b"ENTER SHORT DOWN LONG");
    assert_eq!(f.key(0x0e),N::Paint);
    assert_eq!(f.fields()[0],b"OPEN LONG NOTE");assert_eq!(f.fields()[1],b"longnote");
    assert_eq!(f.key(b'\t'),N::Paint);
    assert_eq!(f.fields()[0],b"OPEN FILE IN NOTES");
    assert_eq!(f.key(0x0e),N::Paint);
    assert_eq!(f.key(b'\n'),N::LongSubmit(Request::Read(name)));
    f.reply_long(&ReadReply::Text(body).encode());
    assert_eq!(f.fields()[0],b"EDIT longnote C01");
    assert_eq!(f.key(b'\t'),N::Close);
    let mut f=Notes::from_files(Recents::new(),name).unwrap();
    f.key(0x0e);f.key(b'\n');f.reply_long(&ReadReply::Text(body).encode());
    assert_eq!(f.key(b'z'),N::Paint);
    assert_eq!(f.key(b'\t'),N::Paint);
    assert_eq!(f.key(b'd'),N::Paint);
    assert_eq!(f.fields()[0],b"LONG DRAFT DISCARDED");
    assert_eq!(f.key(b'\n'),N::Paint);
    assert_eq!(f.key(b'\t'),N::Close);
}

#[test]
fn native_longer_copy_receipt_remembers_copy_and_leaves_original_editing(){
    use desktop_notes::{Notes,Action as N};
    use long_document::{Name,Request,Body,ReadReply,receipt::MutationReceipt};
    let original=Name::parse(b"original").unwrap();
    let copy=Name::parse(b"copy").unwrap();
    let mut n=Notes::new();
    for &key in b"ooriginal"{n.key(key);}
    n.key(0x0e);assert_eq!(n.key(b'\n'),N::LongSubmit(Request::Read(original)));
    n.reply_long(&ReadReply::Text(Body::parse(b"old\ntext").unwrap()).encode());
    n.key(b'x');n.key(0x10);n.key(b'c');
    for &key in b"copy"{n.key(key);}
    assert_eq!(n.key(b'\n'),N::Paint);
    let request=Request::Create(copy,Body::parse(b"xold\ntext").unwrap());
    assert_eq!(n.key(b'\n'),N::LongSubmit(request));
    n.reply_long(&MutationReceipt::new(request,true).unwrap().encode());
    assert_eq!(n.fields()[0],b"COPIED copy");
    assert_eq!(n.key(b'\t'),N::Paint);
    assert_eq!(n.fields()[0],b"EDIT original C02");
    assert_eq!(n.fields()[1],b">xold");
    assert_eq!(n.key(b'\t'),N::Paint);assert_eq!(n.key(b'd'),N::Paint);
    assert_eq!(n.key(b'r'),N::Paint);
    assert_eq!(n.fields()[1],b"copy");
    assert_eq!(n.key(0x0e),N::Paint);
    assert_eq!(n.fields()[1],b"original");
}

#[test]
fn longer_text_pointer_is_page_scoped_and_preserves_exact_body_until_typed_edit(){
    use desktop_notes::{Notes,Action as N,menu_layout};
    let mut f=Notes::new();
    let cell=menu_layout::TEXT_CELL_FIRST+menu_layout::TEXT_CELL_COLUMNS+3;
    assert!(!f.long_text_pointer(cell));f.key(b'n');f.key(b'a');
    assert!(!f.long_text_pointer(cell));f.key(0x0e);
    for &b in b"alpha"{f.key(b);}f.key(0x0e);for &b in b"beta"{f.key(b);}
    let before=f.fields()[1].to_vec();
    assert!(f.long_text_pointer(cell));assert_eq!(f.fields()[1],before);
    assert_eq!(f.fields()[2],b">beta");
    assert_eq!(f.key(b'X'),N::Paint);
    assert_eq!(f.fields()[2],b">beXta");
    assert_eq!(f.key(b'\n'),N::Paint);
    assert!(!f.long_text_pointer(cell));
    assert_eq!(f.fields()[2],b" beXta");
    assert_eq!(f.key(b'\t'),N::Paint);
    assert!(f.long_text_pointer(menu_layout::TEXT_CELL_FIRST+1));
    assert_eq!(f.key(b'Y'),N::Paint);assert_eq!(f.fields()[1],b">Yalpha");
}

#[test]
fn native_document_font_policy_is_scoped_to_the_visible_longer_fields(){
    use desktop_notes::{Notes,Action as N,Recents};
    use long_document::{Name,ReadReply,Body};
    let mut f=Notes::new();
    assert_eq!(f.document_rows(),[false;3]);
    f.key(b'n');f.key(b'a');assert_eq!(f.document_rows(),[false;3]);
    f.key(0x0e);assert_eq!(f.document_rows(),[true;3]);f.key(b'x');
    f.key(0x10);assert_eq!(f.document_rows(),[false;3]);
    f.key(b'c');assert_eq!(f.document_rows(),[false,true,false]);
    f.key(b'\t');assert_eq!(f.document_rows(),[true;3]);
    assert_eq!(f.key(b'\n'),N::Paint);assert_eq!(f.document_rows(),[true;3]);
    f.key(0);assert_eq!(f.document_rows(),[false;3]);
    let name=Name::parse(b"Doc").unwrap();
    let mut f=Notes::from_files(Recents::new(),name).unwrap();
    f.key(0x0e);assert_eq!(f.document_rows(),[false,true,false]);
    f.key(b'\n');f.reply_long(&ReadReply::Text(Body::parse(b"Ab+").unwrap()).encode());
    assert_eq!(f.document_rows(),[true;3]);assert_eq!(f.fields()[1],b">Ab+");
    assert_eq!(f.key(b'\t'),N::Close);assert_eq!(f.document_rows(),[false;3]);
}

#[test]
fn native_256_byte_notes_mode_is_explicit_and_does_not_replace_the_short_or_40_byte_path(){
    use desktop_notes::{Action as N,Notes};
    use long_document::{large_request::{Request,Reply},fragmented_receipt::Outcome};
    let mut f=Notes::new();
    f.key(b'n');for &key in b"large"{f.key(key);}
    assert_eq!(f.fields()[2],b"UP 256 BYTE EDITOR");
    assert_eq!(f.key(0x10),N::Paint);
    for _ in 0..255{assert_eq!(f.key(b'x'),N::Paint);}
    assert_eq!(f.key(b' '),N::Paint);
    assert_eq!(f.key(b'Q'),N::Paint);assert_eq!(f.fields()[3],b"256 BYTE LIMIT");
    assert_eq!(f.key(b'\n'),N::Paint);assert_eq!(f.fields()[3],b"ENT SAVE TAB L007/007R");
    let N::LargeSubmit(Request::Write(m))=f.key(b'\n')else{panic!("explicit second Enter")};
    assert_eq!(m.bytes().len(),256);assert_eq!(m.bytes()[255],b' ');
    f.reply_large(Reply::Write(m,Outcome::Committed));
    assert_eq!(f.fields()[0],b"SAVED large");
    assert_eq!(f.key(b'\t'),N::Paint);
    assert_eq!(f.fields()[0],b"HOME CANVAS NOTES");
    f.key(b'n');f.key(b'a');assert_eq!(f.key(0x0e),N::Paint);
    assert_eq!(f.fields()[3],b"ENT SAVE DN LF UP TOOL");
    let mut short=Notes::new();short.key(b'n');short.key(b'a');assert_eq!(short.key(b'\n'),N::Paint);
    assert_eq!(short.fields()[0],b"NOTE TEXT");
}
#[test]
fn native_256_byte_files_handoff_requires_confirmation_and_exact_read_identity(){
    use desktop_notes::{Action as N,Notes,Recents};
    use long_document::{large_request::{Request,Reply},fragmented_read::Query,snapshot::{Snapshot,Text}};
    let name=terminal_fs::Name::parse(b"large").unwrap();
    let mut notes=Notes::from_files(Recents::new(),name).unwrap();
    assert_eq!(notes.key(0x10),N::Paint);
    assert_eq!(notes.fields()[0],b"OPEN 256 BYTE NOTE");
    assert_eq!(notes.key(b'\t'),N::Paint);
    assert_eq!(notes.fields()[0],b"OPEN FILE IN NOTES");
    assert_eq!(notes.key(0x10),N::Paint);
    let N::LargeSubmit(Request::Read(q))=notes.key(b'\n')else{panic!("read confirmation")};
    let body=[b'A';256];
    notes.reply_large(Reply::Read(Query::new(name,2).unwrap(),Snapshot::Text(Text::new(&body).unwrap())));
    assert_eq!(notes.fields()[3],b"CANNOT READ LONG NOTE");
    let N::LargeSubmit(Request::Read(next))=notes.key(b'\n')else{panic!("explicit retry")};
    assert_eq!(q,next);
    notes.reply_large(Reply::Read(next,Snapshot::Text(Text::new(&body).unwrap())));
    assert_eq!(notes.fields()[0],b"EDIT large C01");
    assert_eq!(notes.key(b'\t'),N::Close);
}

#[test]
fn native_larger_note_selection_marks_only_actual_visible_document_cells(){
    use desktop_notes::{Action as N,Notes};
    let mut f=Notes::new();f.key(b'n');f.key(b'a');f.key(0x10);
    for &k in b"hello world"{f.key(k);}
    f.key(0x10);f.key(b's');for _ in 0..5{f.key(b'l');}
    assert_eq!(f.selection_masks(),[0,0b11111<<7,0]);
    assert_eq!(f.document_rows(),[false,true,true]);
    assert_eq!(f.key(b'\t'),N::Paint);assert_eq!(f.selection_masks(),[0;3]);
    f.key(b'\t');assert_eq!(f.selection_masks(),[0;3]);
}

#[test]
fn native_notes_title_selection_uses_authenticated_menu_lane_without_draft_io(){
    use desktop_notes::{Notes,Action as N,menu_layout};
    let origin=(50u16,50u16);
    let cell=|column:u16|menu_layout::hit(origin,(origin.0+menu_layout::FIELD_X+12*column+5,origin.1+menu_layout::FIELD_ROWS[0]+7));
    let slot=cell(20).unwrap() as usize;
    assert_eq!(menu_layout::ACTIONS[slot].0,b'\t');
    assert!(cell(17).is_none());assert!(cell(22).is_none());
    let mut n=Notes::new();
    for &key in b"ndraft"{assert_eq!(n.key(key),N::Paint);}
    assert_eq!(n.key(0x10),N::Paint);
    for &key in b"cat Cat CAT"{assert_eq!(n.key(key),N::Paint);}
    let original=n.fields().map(|f|f.to_vec());
    assert!(!n.menu_pointer(b'\t'));assert_eq!(n.fields().map(|f|f.to_vec()),original);
    assert_eq!(n.key(0x10),N::Paint);assert!(!n.menu_pointer(b'\t'));
    assert_eq!(n.key(b'f'),N::Paint);for &key in b"cat"{assert_eq!(n.key(key),N::Paint);}
    assert_eq!(n.key(b'\n'),N::Paint);assert_eq!(n.key(b'\n'),N::Paint);
    assert_eq!(n.fields()[0],b"SEL 000-003 C COPY ALL");
    assert!(n.menu_pointer(b'\t'));assert_eq!(n.fields()[0],b"SEL 000-011 C COPY ALL");
    assert_eq!(n.key(b'\t'),N::Paint);assert_eq!(n.key(b'\t'),N::Paint);
    assert!(!n.menu_pointer(b'\t'));assert_eq!(n.fields()[1],b">cat Cat CAT");
}

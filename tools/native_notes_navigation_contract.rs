//! Exact production multiline Notes field receipts; host-only, no guest or storage.
#![allow(dead_code,unused_imports)]
#[path="../userland/rust/src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;
#[path="../userland/rust/src/ui/notes/long_document/mod.rs"]
mod long_document;
#[path="../userland/rust/src/ui/notes/notes_workbench.rs"]
mod notes_workbench;
use long_document::{Name,editor::{Action,Editor,Flow,LargeEditor}};
use std::io::{self,Write};
fn emit(out:&mut impl Write,fields:[&[u8];4])->io::Result<()>{
    for f in fields{
        assert!(!f.is_empty()&&f.len()<=22&&f.iter().all(|&b|(32..=126).contains(&b)));
        out.write_all(&[f.len() as u8])?;out.write_all(f)?;
    }
    Ok(())
}
fn verify<F:Flow>(out:&mut impl Write,mut e:Editor<F>,body:&[u8])->io::Result<usize>{
    assert!(matches!(e.key(0x10),Action::Paint));
    let mut count=0;
    for target in 0..=body.len(){
        assert!(matches!(e.key(b'g'),Action::Paint));
        for b in format!("{target:03}").bytes(){assert!(matches!(e.key(b),Action::Paint));}
        emit(out,e.fields())?;count+=1;
        assert!(matches!(e.key(b'\n'),Action::Paint));
        assert_eq!(e.bytes(),body);emit(out,e.fields())?;count+=1;
        // Independently open a fresh preview from the committed caret and
        // inspect each adjacent row. Cancel without moving the caret.
        for key in [0x10,0x0e]{
            assert!(matches!(e.key(b'g'),Action::Paint));
            assert!(matches!(e.key(key),Action::Paint));
            emit(out,e.fields())?;count+=1;
            assert!(matches!(e.key(b'\t'),Action::Paint));assert_eq!(e.bytes(),body);
        }
    }
    e.key(b'g');for &b in b"999"{e.key(b);}
    emit(out,e.fields())?;count+=1;
    e.key(b'9');emit(out,e.fields())?;count+=1;
    assert!(matches!(e.key(b'\n'),Action::Paint));assert_eq!(e.bytes(),body);
    e.key(b'h');emit(out,e.fields())?;count+=1;
    e.key(b'\t');emit(out,e.fields())?;count+=1;
    assert_eq!(e.bytes(),body);
    Ok(count)
}
fn find_fields(out:&mut impl Write,name:Name)->io::Result<usize>{
    let mut count=0;
    for body in [&[b'a';40][..],&[b'a';256][..]]{
        let mut e=LargeEditor::open_large(name,true,body).unwrap();
        e.key(0x10);e.key(b'f');for _ in 0..20{e.key(b'a');}
        emit(out,e.fields())?;count+=1;
        for key in [b'x',b'\n',b'y',8,b'\n',b'\n',b'\t']{
            assert!(matches!(e.key(key),Action::Paint));
            emit(out,e.fields())?;count+=1;
            assert_eq!(e.bytes(),body);
        }
    }
    for body in [b"12345678901234567890".as_slice(),&[b'a';20]]{
        for mode in [b'r',b'a']{
            let mut b=notes_workbench::Workbench::empty();b.start(body);b.key(b'5');
            for &key in body { b.key(key); }
            emit(out,b.fields())?;count+=1;
            for key in [b'z',b'\n',b'x',8,b'\n']{
                assert_eq!(b.key(key),notes_workbench::Result::Paint);
                emit(out,b.fields())?;count+=1;assert_eq!(b.text(),body);
            }
            b.key(mode);for _ in 0..20{b.key(b'b');}
            emit(out,b.fields())?;count+=1;
            for key in [b'x',b'\n',8,b'\n',b'\t',b'\t',b'\t']{
                assert_eq!(b.key(key),notes_workbench::Result::Paint);
                emit(out,b.fields())?;count+=1;assert_eq!(b.text(),body);
            }
        }
    }
    Ok(count)
}
fn main()->io::Result<()>{
    let name=Name::parse(b"draft").unwrap();
    let mut out=io::BufWriter::new(io::stdout().lock());let mut count=0usize;
    for body in [b"".as_slice(),b"x",&[b'a';40],b"abcdefghijklmnopqrst\nsecond row   "]{
        count+=verify(&mut out,Editor::open(name,true,body).unwrap(),body)?;
    }
    for body in [b"".as_slice(),b"x",&[b'a';256],&[b'\n';256],b"abcdefghijklmnopqrstZ\n\nspaces   and wraps here more words\n"]{
        count+=verify(&mut out,LargeEditor::open_large(name,true,body).unwrap(),body)?;
    }
    count+=find_fields(&mut out,name)?;
    out.flush()?;eprintln!("{count} native Notes navigation field sets");Ok(())
}

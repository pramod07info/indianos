//! Host-only integration fixture: production Manager and its row renderer.
//! Blank app client surfaces are deliberate: these checks concern shell
//! controls, not the guest, storage, kernel, or actual physical input.
#[path = "../userland/rust/src/ui/shell/desktop_window.rs"]
mod policy;
use policy::Manager;
use std::{fs::File, io::{BufWriter, Write}, path::Path};

fn manager(w:u16,h:u16)->Manager {
    let mut b=[0;64];b[..4].copy_from_slice(b"IWM1");
    b[4..8].copy_from_slice(&1u32.to_le_bytes());
    b[8..10].copy_from_slice(&w.to_le_bytes());
    b[10..12].copy_from_slice(&h.to_le_bytes());b[12]=1;
    let (ww,wh,tx,ty)=if w==640{(338,294,266,121)}else{(627,400,617,335)};
    for (at,x,y) in [(16,45u16,75u16),(32,tx,ty)]{
        for (off,v) in [(0,x),(2,y),(4,ww),(6,wh)] {b[at+off..at+off+2].copy_from_slice(&v.to_le_bytes());}
        b[at+8]=1;
    }
    b[48..50].copy_from_slice(&(w/2).to_le_bytes());
    b[50..52].copy_from_slice(&(h/2).to_le_bytes());
    Manager::new(&b).expect("valid host fixture")
}
fn key(m:&mut Manager,byte:u8){m.control(&[b'K',byte]).expect("admitted host desktop key");}
fn query(m:&mut Manager,text:&[u8]){
    for &byte in text{m.control(&[b'Q',byte]).expect("admitted host desktop query");}
}
fn pointer(m:&mut Manager,x:u16,y:u16,buttons:u8){
    let [a,b]=x.to_le_bytes();let [c,d]=y.to_le_bytes();
    m.control(&[b'M',a,b,c,d,buttons]).expect("admitted host desktop pointer");
}
fn click(m:&mut Manager,x:u16,y:u16){pointer(m,x,y,1);pointer(m,x,y,0);}
fn capture(m:&mut Manager,out:&Path,name:&str){
    let (w,h)=m.dimensions();
    // Park clear of left desktop panels, title text and both window maps.
    pointer(m,w-8,100,0);
    capture_scene(m,out,name);
}
fn capture_scene(m:&Manager,out:&Path,name:&str){
    let (w,h)=m.dimensions();
    if std::env::args_os().nth(2).as_deref()==Some(std::ffi::OsStr::new("--benchmark")){
        // Host-only opt-in measurement: no screenshot I/O in timed loop.
        // Optional exact scenario names allow paired runs over the same
        // representative workload without timing unrelated screenshots.
        if let Ok(only)=std::env::var("INDIANOS_NATIVE_BENCHMARK_FILTER"){
            if !only.split(',').any(|scenario|scenario==name){return;}
        }
        let frames=std::env::var("INDIANOS_NATIVE_BENCHMARK_FRAMES").ok()
            .map(|v|v.parse::<usize>().expect("numeric benchmark frame count")).unwrap_or(24);
        assert!((1..=240).contains(&frames),"benchmark frame count must be 1 through 240");
        let mut row=vec![0;w as usize];
        let start=std::time::Instant::now();
        for _ in 0..frames{
            for y in 0..h{
                m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).expect("rendered host shell scanline");
                std::hint::black_box(&row);
            }
        }
        println!("{w}x{h}-{name} {}",start.elapsed().as_nanos());
        return;
    }
    let mut f=BufWriter::new(File::create(out.join(format!("{w}x{h}-{name}.ppm"))).unwrap());
    write!(f,"P6\n{w} {h}\n255\n").unwrap();
    let mut row=vec![0;w as usize];
    let mut bytes=vec![0;w as usize*3];
    for y in 0..h{
        m.render_row(y,&mut row,[0xff0000,0xff00,0xff],|_,_,_|Some(())).expect("rendered host shell scanline");
        for (&p,rgb) in row.iter().zip(bytes.chunks_exact_mut(3)){
            rgb.copy_from_slice(&[(p>>16) as u8,(p>>8) as u8,p as u8]);
        }
        f.write_all(&bytes).unwrap();
    }
    f.flush().unwrap();
}
fn main(){
    let out=std::env::args_os().nth(1).expect("output directory");
    let out=Path::new(&out);
    for (w,h) in [(640u16,480u16),(1280,800)]{
        let mut files=manager(w,h);
        capture(&mut files,out,"files-title-before-minimize");
        let ww=if w==640{338}else{627};
        pointer(&mut files,ww,91,0);capture_scene(&files,out,"files-title-hover");
        capture(&mut files,out,"files-title-hover-cleared");
        if w==1280{
            pointer(&mut files,ww+24,91,0);capture_scene(&files,out,"files-title-tile-hover");
            capture(&mut files,out,"files-title-tile-cleared");
        }else{
            // No tile hitbox at this width, preserving the same original title.
            pointer(&mut files,ww+24,91,0);capture_scene(&files,out,"files-title-tile-hover");
            capture(&mut files,out,"files-title-tile-cleared");
        }
        click(&mut files,ww,91);capture(&mut files,out,"files-title-minimized");
        click(&mut files,145,h-25);capture(&mut files,out,"files-title-restored");

        let mut indexed_visibility=manager(w,h);
        key(&mut indexed_visibility,b'a');key(&mut indexed_visibility,b's');
        query(&mut indexed_visibility,b"commands");key(&mut indexed_visibility,b'\n');
        query(&mut indexed_visibility,b"visibility");
        capture(&mut indexed_visibility,out,"visibility-command-result");
        key(&mut indexed_visibility,b'\n');
        capture(&mut indexed_visibility,out,"visibility-command-open");

        let mut axis=manager(w,h);
        capture(&mut axis,out,"drag-axis-baseline");
        click(&mut axis,602,h-24);click(&mut axis,275,h-161);
        capture(&mut axis,out,"drag-axis-free");
        click(&mut axis,475,h-179);capture(&mut axis,out,"drag-axis-x");
        click(&mut axis,94,h-179);click(&mut axis,275,h-72);click(&mut axis,602,h-24);
        pointer(&mut axis,60,85,1);pointer(&mut axis,17,59,1);pointer(&mut axis,17,59,0);
        capture(&mut axis,out,"drag-axis-x-edge");
        click(&mut axis,602,h-24);click(&mut axis,467,h-218);click(&mut axis,85,h-218);
        click(&mut axis,470,h-218);click(&mut axis,275,h-161);
        click(&mut axis,475,h-179);capture(&mut axis,out,"drag-axis-y");
        click(&mut axis,94,h-179);click(&mut axis,602,h-24);
        pointer(&mut axis,60,85,1);pointer(&mut axis,17,59,1);pointer(&mut axis,17,59,0);
        capture(&mut axis,out,"drag-axis-y-edge");
        click(&mut axis,602,h-24);click(&mut axis,467,h-218);click(&mut axis,85,h-218);
        click(&mut axis,470,h-218);click(&mut axis,275,h-161);click(&mut axis,475,h-179);
        capture(&mut axis,out,"drag-axis-free-restored");
        click(&mut axis,94,h-179);click(&mut axis,275,h-72);click(&mut axis,602,h-24);
        capture(&mut axis,out,"drag-axis-final");

        let mut lock=manager(w,h);
        capture(&mut lock,out,"drag-lock-baseline");
        click(&mut lock,602,h-24);click(&mut lock,94,h-161);
        click(&mut lock,94,h-72);capture(&mut lock,out,"drag-lock-files-on");
        click(&mut lock,602,h-24);capture(&mut lock,out,"drag-lock-pin");
        pointer(&mut lock,60,85,1);pointer(&mut lock,100,105,1);pointer(&mut lock,100,105,0);
        capture(&mut lock,out,"drag-lock-motion-inert");
        click(&mut lock,602,h-24);click(&mut lock,94,h-161);
        click(&mut lock,94,h-72);capture(&mut lock,out,"drag-lock-files-off");
        click(&mut lock,602,h-24);capture(&mut lock,out,"drag-lock-restored");

        let mut reset=manager(w,h);
        capture(&mut reset,out,"drag-reset-baseline");
        click(&mut reset,602,h-24);click(&mut reset,94,h-161);
        click(&mut reset,94,h-72);capture(&mut reset,out,"drag-reset-ready");
        click(&mut reset,475,h-72);capture(&mut reset,out,"drag-reset-applied");
        reset.control(b"K\n").unwrap();capture(&mut reset,out,"drag-reset-undone");
        click(&mut reset,475,h-72);click(&mut reset,602,h-24);
        capture(&mut reset,out,"drag-reset-final");

        let mut settings=manager(w,h);
        capture(&mut settings,out,"drag-settings-baseline");
        click(&mut settings,602,h-24);click(&mut settings,94,h-161);click(&mut settings,500,h-296);
        capture(&mut settings,out,"drag-settings-default");
        for (x,y) in [(94,h-254),(275,h-254),(475,h-254),(94,h-217),(275,h-217),(475,h-217)]{click(&mut settings,x,y);}
        capture(&mut settings,out,"drag-settings-changed");
        click(&mut settings,475,h-72);capture(&mut settings,out,"drag-settings-reset");
        settings.control(b"K\n").unwrap();capture(&mut settings,out,"drag-settings-undone");
        click(&mut settings,475,h-72);click(&mut settings,94,h-72);click(&mut settings,602,h-24);
        capture(&mut settings,out,"drag-settings-final");

        let mut visibility=manager(w,h);
        capture(&mut visibility,out,"visibility-baseline");
        click(&mut visibility,602,h-24);click(&mut visibility,500,h-296);
        capture(&mut visibility,out,"visibility-open");
        click(&mut visibility,94,h-254);capture(&mut visibility,out,"visibility-files-hidden");
        click(&mut visibility,275,h-72);capture(&mut visibility,out,"visibility-undo");
        visibility.control(b"K\n").unwrap();capture(&mut visibility,out,"visibility-redo");
        click(&mut visibility,275,h-254);capture(&mut visibility,out,"visibility-files-restored");
        click(&mut visibility,94,h-217);capture(&mut visibility,out,"visibility-term-hidden");
        click(&mut visibility,495,h-217);capture(&mut visibility,out,"visibility-both-restored");
        click(&mut visibility,94,h-72);click(&mut visibility,602,h-24);
        capture(&mut visibility,out,"visibility-final");

        let mut snap=manager(w,h);
        click(&mut snap,602,h-24);capture(&mut snap,out,"drag-snap-off");
        click(&mut snap,470,h-72);capture(&mut snap,out,"drag-snap-wide");
        snap.control(b"K\n").unwrap();capture(&mut snap,out,"drag-snap-fine");
        snap.control(b"K\n").unwrap();capture(&mut snap,out,"drag-snap-standard");
        click(&mut snap,275,h-161);capture(&mut snap,out,"drag-scope-both");
        click(&mut snap,275,h-179);capture(&mut snap,out,"drag-scope-area");
        snap.control(b"K\n").unwrap();capture(&mut snap,out,"drag-scope-peer");
        snap.control(b"K\n").unwrap();capture(&mut snap,out,"drag-scope-restored");
        click(&mut snap,94,h-179);
        click(&mut snap,275,h-72);capture(&mut snap,out,"drag-snap-on");
        click(&mut snap,602,h-24);
        pointer(&mut snap,60,85,1);pointer(&mut snap,17,74,1);pointer(&mut snap,17,74,0);
        capture(&mut snap,out,"drag-snap-edge");
        click(&mut snap,602,h-24);click(&mut snap,467,h-218);click(&mut snap,85,h-218);
        click(&mut snap,470,h-218);click(&mut snap,275,h-72);capture(&mut snap,out,"drag-snap-disabled");
        click(&mut snap,602,h-24);capture(&mut snap,out,"drag-snap-restored");

        let mut focus=manager(w,h);
        click(&mut focus,602,h-24);click(&mut focus,94,h-72);
        capture(&mut focus,out,"focus-layout-empty");
        click(&mut focus,278,h-255);capture(&mut focus,out,"focus-layout-terminal-review");
        click(&mut focus,278,h-72);capture(&mut focus,out,"focus-layout-terminal-applied");
        click(&mut focus,94,h-255);capture(&mut focus,out,"focus-layout-switch-review");
        click(&mut focus,278,h-72);capture(&mut focus,out,"focus-layout-switch-applied");
        click(&mut focus,278,h-255);click(&mut focus,278,h-72);
        click(&mut focus,470,h-72);capture(&mut focus,out,"focus-layout-restored");
        click(&mut focus,94,h-255);capture(&mut focus,out,"focus-layout-files-review");
        click(&mut focus,94,h-72);capture(&mut focus,out,"focus-layout-cancelled");

        let mut tip=manager(w,h);
        capture(&mut tip,out,"status-tooltip-before");
        pointer(&mut tip,w-90,22,0);capture_scene(&tip,out,"status-tooltip-hover");
        capture(&mut tip,out,"status-tooltip-cleared");
        click(&mut tip,w-90,22);capture(&mut tip,out,"status-tooltip-open");

        let mut status=manager(w,h);
        click(&mut status,602,h-24);click(&mut status,94,h-72);
        click(&mut status,278,h-255);click(&mut status,278,h-72);
        key(&mut status,b'a');click(&mut status,w-90,22);
        capture(&mut status,out,"focus-status-ready");
        let panel=w-434;
        click(&mut status,panel+242,265);click(&mut status,panel+42,228);
        capture(&mut status,out,"focus-layout-pin-live");
        click(&mut status,panel+242,302);
        status.control(&[b'P',1]).expect("real focus invalidation");
        capture(&mut status,out,"focus-layout-pin-stale");

        let mut units=manager(w,h);
        key(&mut units,b'a');key(&mut units,b's');click(&mut units,260,h-240);
        query(&mut units,b"unit conversions");capture(&mut units,out,"unit-conversions-search");
        key(&mut units,b'\n');capture(&mut units,out,"unit-conversions-opened");
        click(&mut units,100,h-58);capture(&mut units,out,"unit-conversions-edit");
        for &k in b"100"{units.control(&[b'U',k]).expect("unit conversion entry");}
        click(&mut units,230,h-278);capture(&mut units,out,"unit-conversions-direct");
        click(&mut units,100,h-236);capture(&mut units,out,"unit-conversions-value");
        click(&mut units,100,h-90);click(&mut units,100,h-58);
        capture(&mut units,out,"unit-conversions-return");

        let mut decimal=manager(w,h);
        key(&mut decimal,b'a');key(&mut decimal,b's');click(&mut decimal,260,h-240);
        query(&mut decimal,b"math");key(&mut decimal,b'\n');
        for &k in b"9+"{decimal.control(&[b'U',k]).expect("integer pending");}
        click(&mut decimal,205,h-274);
        capture(&mut decimal,out,"decimal-mode-open");
        for &k in b"0.1+0.2="{decimal.control(&[b'U',k]).expect("physical decimal action");}
        capture(&mut decimal,out,"decimal-mode-exact");
        for &k in b"x7/3="{decimal.control(&[b'U',k]).expect("physical decimal action");}
        capture(&mut decimal,out,"decimal-mode-truncated");
        for &k in b"x100"{decimal.control(&[b'U',k]).expect("conversion input");}
        click(&mut decimal,310,h-274);click(&mut decimal,250,h-58);
        click(&mut decimal,250,h-90);click(&mut decimal,250,h-90);
        capture(&mut decimal,out,"unit-extra-menu");
        for (slot,name) in ["grams","millilitres","pressure","energy"].iter().enumerate(){
            click(&mut decimal,100,h-236+34*slot as u16);
            capture(&mut decimal,out,&format!("unit-extra-{name}"));
            if *name=="energy"{
                click(&mut decimal,250,h-58);
                capture(&mut decimal,out,"unit-extra-energy-formula");
                click(&mut decimal,100,h-90);
            }
            click(&mut decimal,250,h-90);
            capture(&mut decimal,out,&format!("unit-extra-{name}-reverse"));
            click(&mut decimal,100,h-90);
        }
        for _ in 0..4{click(&mut decimal,100,h-90);}
        capture(&mut decimal,out,"unit-extra-input-kept");
        click(&mut decimal,310,h-62);capture(&mut decimal,out,"decimal-mode-integer-return");

        let mut m=manager(w,h);
        capture(&mut m,out,"launcher-before");
        key(&mut m,b'a');capture(&mut m,out,"launcher-soft-panel");
        key(&mut m,b'a');
        key(&mut m,b'a');key(&mut m,b's');click(&mut m,260,h-240);query(&mut m,b"hindi");key(&mut m,b'\n');
        capture(&mut m,out,"hindi-language-settings");
        click(&mut m,180,h-181);key(&mut m,b'a');key(&mut m,b'1');
        capture(&mut m,out,"hindi-files-title");
        m.control(b"WO").expect("localized switcher");capture(&mut m,out,"hindi-window-switcher");
        m.control(b"Wa").expect("cancel localized switcher");
        key(&mut m,b'2');capture(&mut m,out,"hindi-terminal-title");
        key(&mut m,b'1');key(&mut m,b'a');key(&mut m,b's');click(&mut m,260,h-240);query(&mut m,b"hindi");key(&mut m,b'\n');
        click(&mut m,180,h-181);key(&mut m,b'a');capture(&mut m,out,"hindi-title-restored");

        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,b's');click(&mut m,260,h-240);query(&mut m,b"walkthrough");key(&mut m,b'\n');
        capture(&mut m,out,"tour-start");
        click(&mut m,260,h-58);click(&mut m,105,h-78);capture(&mut m,out,"tour-index-second");
        click(&mut m,110,h-108);click(&mut m,105,h-115);capture(&mut m,out,"tour-tools-lesson");
        click(&mut m,270,h-115);capture(&mut m,out,"tour-tools-catalog");
        click(&mut m,230,h-102);capture(&mut m,out,"tour-data-size");
        click(&mut m,310,h-62);click(&mut m,90,h-57);capture(&mut m,out,"tour-tools-return");
        click(&mut m,269,h-86);capture(&mut m,out,"tour-reset-preview");
        click(&mut m,112,h-86);capture(&mut m,out,"tour-reset-canceled");
        click(&mut m,269,h-86);click(&mut m,269,h-86);capture(&mut m,out,"tour-reset");
        click(&mut m,269,h-86);capture(&mut m,out,"tour-reset-undone");
        // Navigate the genuine guided organizer route with physical-equivalent
        // hitboxes, including the former title-band overlap and lower Cascade.
        click(&mut m,269,h-178);click(&mut m,269,h-178);
        capture(&mut m,out,"tour-organizer-lesson");
        click(&mut m,270,h-115);capture(&mut m,out,"tour-organizer-practice");
        click(&mut m,470,h-160);capture(&mut m,out,"tour-organizer-pair-empty");
        click(&mut m,94,h-255);capture(&mut m,out,"tour-organizer-preview");
        click(&mut m,275,h-72);capture(&mut m,out,"tour-organizer-cascade");
        click(&mut m,94,h-72);click(&mut m,276,h-181);
        capture(&mut m,out,"tour-organizer-return");
        click(&mut m,269,h-178);capture(&mut m,out,"tour-visibility-lesson");
        click(&mut m,270,h-115);capture(&mut m,out,"tour-visibility-practice");
        click(&mut m,94,h-72);capture(&mut m,out,"tour-visibility-return");


        let mut m=manager(w,h);
        click(&mut m,602,h-24);click(&mut m,471,h-255);
        click(&mut m,475,h-72);click(&mut m,475,h-72);
        capture(&mut m,out,"placement-preview-empty");
        click(&mut m,475,h-295);capture(&mut m,out,"placement-map-empty");
        click(&mut m,480,h-295);capture(&mut m,out,"placement-map-empty-free");click(&mut m,480,h-295);
        click(&mut m,470,h-72);click(&mut m,350,h-295);
        capture(&mut m,out,"placement-preview-center");
        click(&mut m,475,h-181);capture(&mut m,out,"placement-preview-selected");
        click(&mut m,475,h-295);capture(&mut m,out,"placement-map-selected");
        click(&mut m,480,h-295);capture(&mut m,out,"placement-map-selected-free");click(&mut m,480,h-295);
        click(&mut m,470,h-72);capture(&mut m,out,"placement-preview-return");
        click(&mut m,272,h-218);capture(&mut m,out,"placement-preview-canceled");

        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,b's');click(&mut m,260,h-240);query(&mut m,b"saved positions");
        click(&mut m,100,h-210);
        capture(&mut m,out,"layout-review");
        click(&mut m,475,h-295);
        capture(&mut m,out,"empty-saved-map");
        click(&mut m,480,h-295);capture(&mut m,out,"empty-saved-map-free");click(&mut m,480,h-295);
        click(&mut m,470,h-72);
        capture(&mut m,out,"layout-review-return");

        let mut m=manager(w,h);
        key(&mut m,b'a');click(&mut m,84,h-90);click(&mut m,84,h-57);
        click(&mut m,245,h-102);capture(&mut m,out,"wallpaper-baseline");
        for _ in 0..3{click(&mut m,100,h-157);}
        capture(&mut m,out,"wallpaper-horizon");
        click(&mut m,100,h-157);capture(&mut m,out,"wallpaper-glow");
        click(&mut m,100,h-102);capture(&mut m,out,"wallpaper-canceled");
        let mut m=manager(w,h);
        key(&mut m,b'a');click(&mut m,84,h-90);click(&mut m,84,h-57);
        click(&mut m,245,h-102);click(&mut m,86,h-76);
        click(&mut m,86,h-157);click(&mut m,245,h-184);click(&mut m,245,h-157);
        click(&mut m,245,h-210);click(&mut m,90,h-102);
        capture(&mut m,out,"recipe-comparison");
        click(&mut m,245,h-76);
        capture(&mut m,out,"recipe-tokens");
        click(&mut m,86,h-76);
        capture(&mut m,out,"recipe-comparison-return");
        let mut m=manager(w,h);
        key(&mut m,b'a');click(&mut m,84,h-90);click(&mut m,84,h-57);click(&mut m,155,h-211);
        click(&mut m,190,h-57);capture(&mut m,out,"contrast-delta");
        key(&mut m,b'\t');key(&mut m,b'\n');capture(&mut m,out,"contrast-delta-return");


        let mut m=manager(w,h);
        for term in [b"grid spotlight".as_slice(),b"live map"]{
            key(&mut m,b'a');key(&mut m,b's');click(&mut m,260,h-240);query(&mut m,term);
            key(&mut m,b'\n');key(&mut m,b'a');
        }
        key(&mut m,b'a');key(&mut m,b's');click(&mut m,260,h-240);query(&mut m,b"help");
        click(&mut m,190,h-80);
        capture(&mut m,out,"recent-routes");
        click(&mut m,100,h-273);capture(&mut m,out,"query-history");
        key(&mut m,b'\t');capture(&mut m,out,"query-history-summary");
        key(&mut m,b'\n');capture(&mut m,out,"query-recalled");
        click(&mut m,190,h-80);click(&mut m,100,h-273);
        click(&mut m,100,h-273);capture(&mut m,out,"query-undo");
        click(&mut m,190,h-80);click(&mut m,100,h-273);
        click(&mut m,270,h-273);capture(&mut m,out,"query-clear-confirm");
        click(&mut m,100,h-80);capture(&mut m,out,"query-clear-cancel");
        click(&mut m,270,h-273);click(&mut m,270,h-80);capture(&mut m,out,"query-cleared");
        click(&mut m,100,h-80);
        click(&mut m,100,h-178);capture(&mut m,out,"favorite-preview");
        click(&mut m,270,h-273);capture(&mut m,out,"favorite-added");
        click(&mut m,100,h-80);click(&mut m,100,h-209);click(&mut m,270,h-273);
        click(&mut m,100,h-80);click(&mut m,270,h-273);
        capture(&mut m,out,"favorite-list");
        click(&mut m,100,h-178);click(&mut m,100,h-273);click(&mut m,100,h-80);
        capture(&mut m,out,"favorite-priority");
        click(&mut m,270,h-273);capture(&mut m,out,"favorite-clear-confirm");
        click(&mut m,100,h-80);capture(&mut m,out,"favorite-clear-cancel");
        click(&mut m,270,h-273);click(&mut m,270,h-80);capture(&mut m,out,"favorite-cleared");
        key(&mut m,b'\t');key(&mut m,b'\t');capture(&mut m,out,"favorite-undo-preview");
        key(&mut m,b'\n');capture(&mut m,out,"favorite-undo-restored");

        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,b'g');key(&mut m,b'\t');key(&mut m,b'\t');key(&mut m,b'\n');
        click(&mut m,280,h-130);
        capture(&mut m,out,"screen-tones");
        click(&mut m,190,h-86);
        capture(&mut m,out,"screen-colors");
        click(&mut m,318,h-274);capture(&mut m,out,"screen-pixels");
        click(&mut m,295,h-86);
        capture(&mut m,out,"screen-endpoints");

        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,0x10);key(&mut m,b'\n');click(&mut m,250,h-202);
        m.control(b"U9").expect("calculator input");
        click(&mut m,310,h-274);click(&mut m,250,h-58);
        click(&mut m,100,h-140);click(&mut m,250,h-69);
        key(&mut m,b'\t');capture(&mut m,out,"calculator-memory-undo-preview");
        key(&mut m,b'\n');capture(&mut m,out,"calculator-memory-undo");
        key(&mut m,b'\t');key(&mut m,b'\t');capture(&mut m,out,"calculator-memory-redo-preview");
        click(&mut m,310,h-274);capture(&mut m,out,"calculator-memory-redone");
        click(&mut m,310,h-274);capture(&mut m,out,"calculator-memory-undo-again");
        click(&mut m,250,h-69);capture(&mut m,out,"calculator-memory-clear-again");
        click(&mut m,100,h-69);click(&mut m,100,h-90);
        for &byte in b"x12+3="{m.control(&[b'U',byte]).expect("calculator input");}
        capture(&mut m,out,"calculator-repeat-ready");
        m.control(b"U=").expect("calculator repeat");
        capture(&mut m,out,"calculator-repeat-result");
        m.control(b"U7").expect("new entry");m.control(b"U=").expect("inert repeat");
        capture(&mut m,out,"calculator-repeat-cleared");
        for &byte in b"x12+9e"{m.control(&[b'U',byte]).expect("clear only entry");}
        capture(&mut m,out,"calculator-clear-entry-key");
        m.control(b"U8").expect("replacement entry");
        click(&mut m,310,h-213);capture(&mut m,out,"calculator-clear-entry-pointer");
        for &byte in b"3="{m.control(&[b'U',byte]).expect("complete expression");}
        capture(&mut m,out,"calculator-clear-entry-result");
        for &byte in b"x12+"{m.control(&[b'U',byte]).expect("stage cancellation");}
        capture(&mut m,out,"calculator-cancel-op-ready");
        click(&mut m,310,h-213);capture(&mut m,out,"calculator-cancel-op-pointer");
        for &byte in b"*9c"{m.control(&[b'U',byte]).expect("busy cancellation blocked");}
        capture(&mut m,out,"calculator-cancel-op-busy");
        for &byte in b"ec"{m.control(&[b'U',byte]).expect("explicit clear then cancel");}
        capture(&mut m,out,"calculator-cancel-op-key");
        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,0x10);key(&mut m,b'\n');click(&mut m,250,h-202);
        for &byte in b"2+3=x4+5="{m.control(&[b'U',byte]).expect("retained calculation");}
        click(&mut m,310,h-274);click(&mut m,318,h-274);capture(&mut m,out,"calculator-history-summary");
        click(&mut m,270,h-90);capture(&mut m,out,"calculator-history-statistics");
        click(&mut m,100,h-90);capture(&mut m,out,"calculator-statistics-back");


        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,0x10);key(&mut m,b'\n');click(&mut m,250,h-152);
        for &byte in b"2147483649i"{m.control(&[b'U',byte]).expect("converter input");}
        key(&mut m,b'\t');key(&mut m,b'\n');capture(&mut m,out,"converter-bit-review");
        for &byte in b"1xn"{m.control(&[b'U',byte]).expect("inert converter input");}
        capture(&mut m,out,"converter-bit-review-inert");
        click(&mut m,227,h-62);capture(&mut m,out,"converter-byte-order");
        click(&mut m,227,h-62);capture(&mut m,out,"converter-word-halves");
        for &byte in b"9x"{m.control(&[b'U',byte]).expect("inert word review");}
        capture(&mut m,out,"converter-word-inert");
        click(&mut m,145,h-62);capture(&mut m,out,"converter-word-signed");
        click(&mut m,310,h-62);capture(&mut m,out,"converter-word-back");
        click(&mut m,318,h-274);capture(&mut m,out,"converter-swap-preview");
        click(&mut m,310,h-62);capture(&mut m,out,"converter-swap-back");
        click(&mut m,145,h-62);click(&mut m,270,h-94);click(&mut m,310,h-274);
        click(&mut m,227,h-62);click(&mut m,100,h-124);click(&mut m,100,h-96);
        click(&mut m,270,h-124);click(&mut m,100,h-62);
        click(&mut m,298,h-96);capture(&mut m,out,"converter-field-extract-review");
        key(&mut m,b'\n');capture(&mut m,out,"converter-field-extract-canceled");
        click(&mut m,298,h-96);click(&mut m,100,h-62);capture(&mut m,out,"converter-field-extract-applied");
        click(&mut m,100,h-104);capture(&mut m,out,"converter-field-extract-undo");
        click(&mut m,100,h-62);capture(&mut m,out,"converter-field-extract-undone");
        click(&mut m,100,h-104);capture(&mut m,out,"converter-field-extract-redo");
        click(&mut m,100,h-62);capture(&mut m,out,"converter-field-extract-redone");
        click(&mut m,100,h-104);click(&mut m,100,h-62);capture(&mut m,out,"converter-field-extract-restored");
        click(&mut m,310,h-62);click(&mut m,310,h-62);click(&mut m,310,h-62);
        click(&mut m,310,h-62);
        click(&mut m,310,h-62);capture(&mut m,out,"converter-bit-review-return");
        for &byte in b"nx4294967295t"{m.control(&[b'U',byte]).expect("duration input");}
        click(&mut m,310,h-186);capture(&mut m,out,"converter-duration-review");
        for &byte in b"1xn"{m.control(&[b'U',byte]).expect("inert duration input");}
        capture(&mut m,out,"converter-duration-inert");
        click(&mut m,227,h-62);click(&mut m,88,h-62);click(&mut m,310,h-93);m.control(b"U1").expect("duration offset");
        click(&mut m,270,h-62);capture(&mut m,out,"converter-duration-math-overflow");
        key(&mut m,b'\n');capture(&mut m,out,"converter-duration-math-edit-back");
        click(&mut m,230,h-93);click(&mut m,270,h-62);capture(&mut m,out,"converter-duration-math-subtract");
        click(&mut m,100,h-62);capture(&mut m,out,"converter-duration-math-applied");
        click(&mut m,230,h-93);capture(&mut m,out,"converter-duration-math-undone");
        click(&mut m,230,h-93);capture(&mut m,out,"converter-duration-math-redone");
        click(&mut m,230,h-93);capture(&mut m,out,"converter-duration-math-restored");
        click(&mut m,310,h-186);
        click(&mut m,310,h-62);capture(&mut m,out,"converter-duration-return");
        click(&mut m,310,h-124);click(&mut m,150,h-93);click(&mut m,270,h-62);
        capture(&mut m,out,"duration-zero-applied");
        click(&mut m,230,h-93);capture(&mut m,out,"duration-zero-undone");
        click(&mut m,230,h-93);capture(&mut m,out,"duration-zero-redone");
        for &byte in b"nx255"{m.control(&[b'U',byte]).expect("radix input");}
        click(&mut m,310,h-186);capture(&mut m,out,"converter-radix-255");
        for &byte in b"1xht"{m.control(&[b'U',byte]).expect("inert radix input");}
        capture(&mut m,out,"converter-radix-inert");
        key(&mut m,b'\n');capture(&mut m,out,"converter-radix-return");
        for &byte in b"x4294967295"{m.control(&[b'U',byte]).expect("radix max input");}
        click(&mut m,310,h-186);capture(&mut m,out,"converter-radix-max");
        click(&mut m,310,h-62);m.control(b"U1").expect("overflow");
        click(&mut m,310,h-186);capture(&mut m,out,"converter-radix-blocked");
        m.control(b"U\x08").expect("recover overflow");capture(&mut m,out,"converter-radix-recovered");
        for &byte in b"xhff"{m.control(&[b'U',byte]).expect("hexadecimal input");}
        capture(&mut m,out,"converter-hex-bases");
        click(&mut m,310,h-213);capture(&mut m,out,"converter-hex-all-radices");
        for &byte in b"1xn"{m.control(&[b'U',byte]).expect("inert hexadecimal review");}
        capture(&mut m,out,"converter-hex-all-radices-inert");
        key(&mut m,b'\n');capture(&mut m,out,"converter-hex-review-return");
        click(&mut m,310,h-186);capture(&mut m,out,"converter-hex-digit-after-review");


        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,0x10);key(&mut m,b'\n');click(&mut m,250,h-102);
        for &byte in b"1099511627899t" {m.control(&[b'U',byte]).expect("capacity input");}
        click(&mut m,155,h-62);capture(&mut m,out,"capacity-all");
        key(&mut m,b'\t');key(&mut m,b'\n');capture(&mut m,out,"capacity-si");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-si-return");
        click(&mut m,310,h-62);
        m.control(b"Uf").expect("select forward SI");capture(&mut m,out,"capacity-forward-si");
        click(&mut m,155,h-62);capture(&mut m,out,"capacity-forward-si-review");
        click(&mut m,310,h-62);click(&mut m,300,h-213);capture(&mut m,out,"capacity-forward-iec-restored");
        for &byte in b"s2" {m.control(&[b'U',byte]).expect("capacity input");}
        capture(&mut m,out,"capacity-reverse-iec");
        click(&mut m,280,h-213);capture(&mut m,out,"capacity-reverse-si");
        click(&mut m,155,h-62);capture(&mut m,out,"capacity-reverse-si-review");
        click(&mut m,200,h-229);capture(&mut m,out,"capacity-fit-button");
        click(&mut m,305,h-278);capture(&mut m,out,"capacity-block-512");
        click(&mut m,150,h-98);capture(&mut m,out,"capacity-block-4096");
        click(&mut m,230,h-98);capture(&mut m,out,"capacity-block-8192");
        click(&mut m,310,h-98);capture(&mut m,out,"capacity-block-65536");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-block-compare-count");
        click(&mut m,150,h-62);capture(&mut m,out,"capacity-block-compare-padding");
        click(&mut m,230,h-62);capture(&mut m,out,"capacity-block-compare-total");
        click(&mut m,310,h-62);capture(&mut m,out,"capacity-block-compare-back");
        click(&mut m,317,h-278);capture(&mut m,out,"capacity-block-fit-shortfall");
        click(&mut m,270,h-62);capture(&mut m,out,"capacity-block-limit-entered");
        key(&mut m,b'\t');key(&mut m,b'\n');capture(&mut m,out,"capacity-block-gap-entered");
        key(&mut m,b'\n');capture(&mut m,out,"capacity-block-gap-return");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-block-limit-back");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-block-fit-back");
        click(&mut m,200,h-62);capture(&mut m,out,"capacity-custom-block-seeded");
        key(&mut m,b'\n');capture(&mut m,out,"capacity-custom-block-initial-cancel");
        click(&mut m,200,h-62);m.control(b"Ux").expect("clear temporary block");
        for &digit in b"1048577"{m.control(&[b'U',digit]).expect("custom block input");}
        capture(&mut m,out,"capacity-custom-block-rejected");
        m.control(b"U6").expect("inert rejected digit");m.control(b"U\x08").expect("recover block prefix");m.control(b"U6").expect("complete exact size");
        capture(&mut m,out,"capacity-custom-block-recovered");
        click(&mut m,270,h-62);capture(&mut m,out,"capacity-custom-block-applied");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-custom-block-preset-comparison");
        click(&mut m,310,h-62);capture(&mut m,out,"capacity-custom-block-compare-back");
        click(&mut m,200,h-62);m.control(b"Ux").expect("clear custom block");m.control(b"U0").expect("zero custom block");
        capture(&mut m,out,"capacity-custom-block-zero");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-custom-block-zero-cancel");
        click(&mut m,310,h-98);
        click(&mut m,270,h-62);capture(&mut m,out,"capacity-block-plan-back");
        click(&mut m,166,h-62);capture(&mut m,out,"capacity-fit-shortfall");
        for &byte in b"9s"{m.control(&[b'U',byte]).expect("inert capacity comparison");}
        capture(&mut m,out,"capacity-fit-inert");
        click(&mut m,100,h-94);capture(&mut m,out,"capacity-fit-usage");
        click(&mut m,100,h-62);click(&mut m,270,h-94);capture(&mut m,out,"capacity-fit-limit-units");
        click(&mut m,270,h-62);capture(&mut m,out,"capacity-rounded-limit-fit");
        for &byte in b"9s"{m.control(&[b'U',byte]).expect("inert rounded review");}
        capture(&mut m,out,"capacity-rounded-limit-inert");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-rounded-limit-return");
        click(&mut m,100,h-62);click(&mut m,250,h-62);click(&mut m,260,h-62);
        click(&mut m,310,h-62);click(&mut m,280,h-213);capture(&mut m,out,"capacity-reverse-iec-restored");
        click(&mut m,155,h-62);capture(&mut m,out,"capacity-transfer-blocked");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-transfer-inert");
        click(&mut m,310,h-62);
        for &byte in b"sxs" {m.control(&[b'U',byte]).expect("capacity input");}
        click(&mut m,155,h-62);capture(&mut m,out,"capacity-transfer-ready");
        click(&mut m,100,h-62);capture(&mut m,out,"capacity-transferred");
        for &byte in b"sxk18014398509481983"{m.control(&[b'U',byte]).expect("capacity boundary input");}
        capture(&mut m,out,"capacity-reverse-iec-boundary");
        click(&mut m,280,h-213);capture(&mut m,out,"capacity-reverse-si-boundary");

        let mut m=manager(w,h);
        m.control(b"WO").expect("open standard switcher");
        capture(&mut m,out,"switcher-hover-before");
        pointer(&mut m,(w-432)/2+35,(h-176)/2+68,0);
        capture_scene(&m,out,"switcher-hover-files");
        pointer(&mut m,(w-432)/2+340,(h-176)/2+16,0);
        capture_scene(&m,out,"switcher-hover-cancel");
        capture(&mut m,out,"switcher-hover-cleared");

        let mut hover=manager(w,h);
        key(&mut hover,b'a');key(&mut hover,b'\t');
        capture(&mut hover,out,"launcher-hover-before");
        pointer(&mut hover,100,h-130,0);capture_scene(&hover,out,"launcher-hover-terminal");
        capture(&mut hover,out,"launcher-hover-cleared");
        pointer(&mut hover,100,h-130,0);key(&mut hover,b'\n');
        capture(&mut hover,out,"launcher-hover-keyboard-files");
        pointer(&mut hover,320,h-25,0);capture_scene(&hover,out,"dock-hover-terminal");
        capture(&mut hover,out,"dock-hover-cleared");
        pointer(&mut hover,180,h-25,0);capture_scene(&hover,out,"dock-tooltip-active-files");
        key(&mut hover,b'2');key(&mut hover,b'm');
        pointer(&mut hover,320,h-25,0);capture_scene(&hover,out,"dock-tooltip-restore");
        capture(&mut hover,out,"dock-tooltip-restore-cleared");
        pointer(&mut hover,95,h-25,0);capture_scene(&hover,out,"dock-tooltip-apps");
        pointer(&mut hover,467,h-25,0);capture_scene(&hover,out,"dock-tooltip-settings");
        pointer(&mut hover,553,h-25,0);capture_scene(&hover,out,"dock-tooltip-more");
        pointer(&mut hover,602,h-25,0);capture_scene(&hover,out,"dock-tooltip-windows");

        let mut style=manager(w,h);
        key(&mut style,b'a');key(&mut style,b'g');click(&mut style,115,h-237);
        click(&mut style,275,h-274);click(&mut style,110,h-200);
        click(&mut style,110,h-242);click(&mut style,110,h-118);click(&mut style,110,h-149);
        key(&mut style,b'a');
        pointer(&mut style,320,h-25,0);capture_scene(&style,out,"dock-tooltip-large");
        key(&mut style,b'a');
        for _ in 0..3{key(&mut style,0x10);}
        key(&mut style,b'\n');key(&mut style,0x10);key(&mut style,b'\n');
        capture(&mut style,out,"theme-large-baseline");
        click(&mut style,100,h-143);capture(&mut style,out,"theme-large-preview");
        click(&mut style,100,h-143);capture(&mut style,out,"theme-large-stopped");
        click(&mut style,245,h-102);capture(&mut style,out,"style-large-baseline");
        click(&mut style,245,h-168);
        for _ in 0..3{click(&mut style,100,h-142);}
        capture(&mut style,out,"style-large-horizon");
        click(&mut style,245,h-194);click(&mut style,100,h-90);
        capture(&mut style,out,"style-large-return");
        click(&mut style,245,h-64);
        click(&mut style,245,h-157);click(&mut style,100,h-157);
        capture(&mut style,out,"gallery-large-focus");
        click(&mut style,100,h-130);capture(&mut style,out,"gallery-large-live");
        click(&mut style,100,h-130);click(&mut style,100,h-102);
        capture(&mut style,out,"gallery-large-return");
        click(&mut style,100,h-64);capture(&mut style,out,"recipe-large-empty");
        click(&mut style,100,h-142);click(&mut style,245,h-168);click(&mut style,245,h-142);
        capture(&mut style,out,"recipe-large-draft");
        click(&mut style,100,h-116);capture(&mut style,out,"recipe-large-preview");
        click(&mut style,245,h-116);capture(&mut style,out,"recipe-large-stop");
        click(&mut style,245,h-194);capture(&mut style,out,"recipe-large-recovery");
        click(&mut style,100,h-103);capture(&mut style,out,"recipe-large-compare");
        click(&mut style,245,h-70);capture(&mut style,out,"recipe-large-tokens");
        click(&mut style,100,h-70);capture(&mut style,out,"recipe-large-compare-return");
        click(&mut style,100,h-70);click(&mut style,100,h-130);
        click(&mut style,100,h-194);
        click(&mut style,100,h-90);key(&mut style,b'a');capture(&mut style,out,"style-large-canceled");
        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,b'g');click(&mut m,115,h-237);
        click(&mut m,275,h-274);click(&mut m,110,h-200);
        click(&mut m,110,h-242);click(&mut m,110,h-118);click(&mut m,110,h-149);
        key(&mut m,b'a');
        key(&mut m,b'a');key(&mut m,b's');query(&mut m,b"documents");
        click(&mut m,96,h-164);capture(&mut m,out,"app-search-large-query");
        click(&mut m,60,h-25);
        m.control(b"WO").expect("open enlarged switcher");capture(&mut m,out,"window-switcher-large-labels");
        pointer(&mut m,(w-432)/2+35,(h-204)/2+70,0);
        capture_scene(&m,out,"switcher-hover-large-files");
        capture(&mut m,out,"switcher-hover-large-cleared");
        click(&mut m,(w-432)/2+100,(h-204)/2+149);
        capture(&mut m,out,"window-switcher-large-pointer-activated");
        key(&mut m,b'1');key(&mut m,b'a');
        m.control(b"Vj").expect("open accessible session menu");
        capture(&mut m,out,"session-large-menu");
        click(&mut m,180,h-155);assert_eq!(m.launcher_mode(),6);
        capture(&mut m,out,"session-large-confirm");
        m.control(b"Vp").expect("unarmed approval ignored");assert_eq!(m.launcher_mode(),6);
        m.control(b"Vy").expect("arm only");assert_eq!(m.launcher_mode(),9);
        capture(&mut m,out,"session-large-armed");
        click(&mut m,180,h-82);assert_eq!(m.launcher_mode(),6);
        m.control(b"Vp").expect("disarmed approval ignored");assert_eq!(m.launcher_mode(),6);
        capture(&mut m,out,"session-large-disarmed");
        click(&mut m,180,h-150);assert_eq!(m.launcher_mode(),5);
        click(&mut m,270,h-190);click(&mut m,180,h-75);
        capture(&mut m,out,"session-large-guide");
        m.control(b"Vy").expect("guide y ignored");m.control(b"Vp").expect("guide p ignored");
        assert_eq!(m.launcher_mode(),5);capture(&mut m,out,"session-large-guide-inert");
        key(&mut m,b'a');key(&mut m,b'a');click(&mut m,305,h-57);click(&mut m,250,h-102);
        click(&mut m,300,h-213);capture(&mut m,out,"utility-family-large-labels");
        for &byte in b"18446744073709551615t"{m.control(&[b'U',byte]).expect("large exact capacity input");}
        capture(&mut m,out,"capacity-large-max-byte-input");
        for &byte in b"st2"{m.control(&[b'U',byte]).expect("large reverse capacity input");}
        capture(&mut m,out,"capacity-large-reverse-exact");
        m.control(b"Uf").expect("large reverse family switch");capture(&mut m,out,"capacity-large-reverse-si");
        click(&mut m,310,h-62);click(&mut m,100,h-202);
        for &byte in b"s2147483648/s1="{m.control(&[b'U',byte]).expect("large calculator input");}
        capture(&mut m,out,"calculator-large-overflow");
        for &byte in b"x12+3=="{m.control(&[b'U',byte]).expect("large calculator repeat");}
        capture(&mut m,out,"calculator-large-repeat");
        click(&mut m,310,h-274);click(&mut m,100,h-236);
        capture(&mut m,out,"calculator-large-history-detail");
        click(&mut m,100,h-90);click(&mut m,250,h-58);
        click(&mut m,100,h-140);click(&mut m,250,h-69);
        key(&mut m,b'\t');capture(&mut m,out,"calculator-large-memory-preview");
        key(&mut m,b'\n');capture(&mut m,out,"calculator-large-memory-restored");
        click(&mut m,100,h-69);click(&mut m,100,h-90);click(&mut m,310,h-62);click(&mut m,100,h-152);
        for &byte in b"4294967295"{m.control(&[b'U',byte]).expect("large decimal input");}
        capture(&mut m,out,"converter-large-decimal");
        m.control(b"Ui").expect("large binary mode");capture(&mut m,out,"converter-large-binary");
        m.control(b"Uh").expect("large hex mode");m.control(b"Uf").expect("large overflow");
        capture(&mut m,out,"converter-large-hex-overflow");
        m.control(b"U\x08").expect("recover after overflow");m.control(b"Ut").expect("large time conversion");
        capture(&mut m,out,"converter-large-seconds");
        key(&mut m,b'a');key(&mut m,b'a');key(&mut m,b'g');
        click(&mut m,170,h-200);click(&mut m,295,h-88);
        click(&mut m,160,h-55);click(&mut m,100,h-82);
        capture(&mut m,out,"display-tools-large-labels");
        click(&mut m,160,h-55);click(&mut m,160,h-183);
        capture(&mut m,out,"display-preset-large-review");
        key(&mut m,b'\n');click(&mut m,100,h-82);
        click(&mut m,270,h-111);click(&mut m,270,h-94);
        capture(&mut m,out,"display-overlap-large-details");
        click(&mut m,100,h-94);click(&mut m,100,h-94);
        click(&mut m,75,h-82);click(&mut m,190,h-88);
        capture(&mut m,out,"layout-guide-large");
        click(&mut m,270,h-84);capture(&mut m,out,"layout-details-large");
        click(&mut m,100,h-84);click(&mut m,270,h-117);
        capture(&mut m,out,"layout-gaps-large");
        click(&mut m,100,h-84);click(&mut m,100,h-84);

        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,b's');click(&mut m,260,h-240);query(&mut m,b"live map");key(&mut m,b'\n');
        click(&mut m,270,h-94);capture(&mut m,out,"overlap-details");
        click(&mut m,100,h-94);click(&mut m,205,h-94);capture(&mut m,out,"workspace-usage");
        click(&mut m,270,h-94);capture(&mut m,out,"workspace-usage-arrange");
        click(&mut m,500,h-180);capture(&mut m,out,"workspace-usage-arrange-back");
        click(&mut m,100,h-94);capture(&mut m,out,"workspace-usage-return");

        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,b'g');click(&mut m,170,h-200);click(&mut m,295,h-88);
        click(&mut m,100,h-183);capture(&mut m,out,"display-grid-fine-off");
        click(&mut m,270,h-94);capture(&mut m,out,"display-grid-fine");
        click(&mut m,100,h-94);capture(&mut m,out,"display-grid-fine-home");
        click(&mut m,190,h-82);capture(&mut m,out,"display-grid-fine-reset");
        click(&mut m,290,h-82);capture(&mut m,out,"display-grid-fine-undo");
        click(&mut m,100,h-183);click(&mut m,190,h-133);click(&mut m,100,h-94);
        click(&mut m,160,h-55);click(&mut m,270,h-145);
        capture(&mut m,out,"display-fine-preset-review");
        key(&mut m,b'\n');capture(&mut m,out,"display-fine-preset-cancel");
        click(&mut m,270,h-145);click(&mut m,270,h-82);
        click(&mut m,100,h-82);capture(&mut m,out,"display-fine-preset-applied");
        click(&mut m,290,h-82);capture(&mut m,out,"display-fine-preset-undo");
        click(&mut m,160,h-55);click(&mut m,160,h-183);
        capture(&mut m,out,"display-preset-review");
        key(&mut m,b'\n');capture(&mut m,out,"display-preset-cancel");
        key(&mut m,b'\n');key(&mut m,b'\t');key(&mut m,b'\n');
        click(&mut m,100,h-82);capture(&mut m,out,"display-preset-applied");
        click(&mut m,290,h-82);capture(&mut m,out,"display-preset-undo");
        click(&mut m,160,h-55);click(&mut m,270,h-82);
        capture(&mut m,out,"display-preset-redo-review");
        key(&mut m,b'\n');capture(&mut m,out,"display-preset-redo-cancel");
        key(&mut m,b'\n');key(&mut m,b'\t');key(&mut m,b'\n');
        click(&mut m,100,h-82);capture(&mut m,out,"display-preset-redone");
        click(&mut m,290,h-82);

        let mut m=manager(w,h);
        key(&mut m,b'a');key(&mut m,b'g');click(&mut m,115,h-237);
        click(&mut m,275,h-274);click(&mut m,110,h-124);click(&mut m,110,h-179);
        for group in 1..=3{
            capture(&mut m,out,&format!("reading-review-{group}"));
            if group<3{click(&mut m,270,h-107);}
        }
        click(&mut m,105,h-68);capture(&mut m,out,"reading-canceled");
        click(&mut m,110,h-179);click(&mut m,270,h-68);capture(&mut m,out,"reading-applied");
        click(&mut m,272,h-87);capture(&mut m,out,"reading-undone");

        let mut m=manager(w,h);
        click(&mut m,w-90,22);click(&mut m,w-434+240,262);key(&mut m,b'\t');
        capture(&mut m,out,"pin-preview");
        key(&mut m,b'\n');
        capture(&mut m,out,"pin-applied");
        click(&mut m,w-434+78,302);click(&mut m,w-434+247,302);
        for _ in 0..4{key(&mut m,b'\t');}
        capture(&mut m,out,"pin-undo-preview");
        key(&mut m,b'\n');capture(&mut m,out,"pin-undo-applied");
        click(&mut m,w-434+247,339);capture(&mut m,out,"pin-redo-applied");
        click(&mut m,w-434+240,262);click(&mut m,w-434+78,302);
        capture(&mut m,out,"pin-undo-reset");

        let mut m=manager(w,h);
        click(&mut m,w-90,22);click(&mut m,w-434+78,262);
        click(&mut m,w-434+244,226);click(&mut m,w-434+78,302);capture(&mut m,out,"held-pointer-edges");
        click(&mut m,w-434+78,226);click(&mut m,w-434+244,226);
        click(&mut m,w-434+247,262);capture(&mut m,out,"live-pointer-edges");
    }
}

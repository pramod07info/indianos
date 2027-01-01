//! Whole-frame host fingerprints including native icons, all six palettes,
//! and high contrast. Compared with b63d344: only 155 glyph pixels in five
//! reserved gutters changed in each captured viewport/palette combination.
use super::*;
#[test]
fn shell_palettes_and_icons_keep_exact_shell_pixels() {
    let masks = [0x00ff0000, 0x0000ff00, 0x000000ff];
    let cases = [CrystalLight, CrystalDark, MinimalPearl, AuroraNature, PrismNight, WorkgridFocus];
    for (width,height) in [(800u16,600u16),(1280,800)] {
        let frame = DesktopFrame {
            width, height, front: 1, launcher: false,
            windows: [
                WindowFrame {x:45,y:75,width:338,height:294,minimized:false},
                WindowFrame {x:width-374,y:height-359,width:338,height:294,minimized:false}
            ],
            pointer_x:width/2,pointer_y:height/2,
        };
        let mut policy = Manager::new(&frame.wire()).unwrap();
        let mut row = vec![0u32;width as usize];
        let mut result = [0;8];
        for (i,theme) in cases.into_iter().chain([CrystalLight,CrystalDark]).enumerate() {
            policy.theme=theme;
            policy.access=if i>=6 {HIGH_CONTRAST} else {0};
            let mut hash=0xcbf29ce484222325u64;
            for y in 0..height {
                policy.render_row(y,&mut row,masks,|_,_,_|Some(())).unwrap();
                // Intentional native dock polish removes only the four
                // tiny corners, including the focused indicator corners.
                // Independently check their new dock-color values, then
                // reconstruct precisely those old corner pixels so the
                // historical full-frame fingerprint still guards every
                // other pixel. High Contrast keeps the old square geometry.
                if i<6{
                    let offset=i32::from(height-y);
                    let inset=match offset{34|10=>2,33|11=>1,_=>0};
                    if inset!=0{
                        let p=theme.palette();let rgb=|(r,g,b):(u32,u32,u32)|r<<16|g<<8|b;
                        for (left,w,focused,button) in [(20,90,false,true),(120,122,true,true),
                                (252,150,false,false),(412,110,false,false),(528,50,false,false),(582,50,false,false)]{
                            let legacy=if focused&&offset<=11{p.highlight}else if button{p.button}else{p.shell};
                            for x in (left..left+inset).chain(left+w-inset..left+w){
                                assert_eq!(row[x],rgb(p.dock),"dock corner {x},{y}");
                                row[x]=rgb(legacy);
                            }
                        }
                    }
                }
                // New Files minimize button occupies one reserved title
                // rectangle, independently checked in every palette. Restore
                // exactly its prior title color for the unchanged legacy hash.
                #[cfg(not(feature="slint-about"))]
                if (83..101).contains(&y){
                    let p=theme.palette();
                    let rgb=|(r,g,b):(u32,u32,u32)|r<<16|g<<8|b;
                    let title=if i>=6{0x161c24}else{rgb(p.title)};
                    let button=if i>=6{0x1a3260}else{rgb(p.button)};
                    for x in 329..347{
                        let glyph=(91..93).contains(&y)&&(334..342).contains(&x);
                        assert_eq!(row[x],if glyph{0xffffff}else{button},"Files minimize {x},{y}");
                        row[x]=title;
                    }
                }
                for byte in row.iter().flat_map(|c|c.to_le_bytes()) {
                    hash=(hash^u64::from(byte)).wrapping_mul(0x100000001b3);
                }
            }
            result[i]=hash;
        }
        let expected = match (width,height) {
            (800,600) => [
                0xc5512717ccf93b1e, 0xfd7085b5c75dcd82, 0xf3f5418d484922d6, 0x8342efac70f92ac8,
                0xf38cbbce0517998f, 0xda1d5a72e7d24527, 0x2a866ffe1cc4e55e, 0x95723d81d7af28a3,
            ],
            (1280,800) => [
                0x003589b419f00f16, 0x5c26d36a98ce7d52, 0x996dd426dc29bee6, 0x46bea620cd88b1bf,
                0x3ca4204000dd8f58, 0x9b973632af5bcef3, 0x6149a33bac8abec2, 0x561033a3fdf04f0f,
            ],
            _ => unreachable!(),
        };
        assert_eq!(result, expected, "shell pixels changed at {width}x{height}");
    }
}

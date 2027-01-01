//! Bounded analysis of an inclusive field in an entered unsigned 32-bit
//! word. This is local arithmetic, never a read of memory or devices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BitRange {
    low: u8,
    high: u8,
    high_active: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Field {
    pub mask: u32,
    pub unsigned: u32,
    pub signed: i32,
    pub width: u8,
}
impl BitRange {
    pub(super) fn at(index: u8) -> Option<Self> {
        (index<32).then_some(Self{low:index,high:index,high_active:true})
    }
    pub(super) fn endpoints(self)->(u8,u8){(self.low,self.high)}
    pub(super) fn high_active(self)->bool{self.high_active}
    pub(super) fn choose(&mut self,high:bool){self.high_active=high;}
    fn bounds(self)->(u8,u8,u8){
        if self.high_active{(self.high,self.low,31)}else{(self.low,0,self.high)}
    }
    pub(super) fn can_move(self,up:bool)->bool{
        let (index,min,max)=self.bounds();
        if up{index<max}else{index>min}
    }
    pub(super) fn move_by(&mut self,up:bool,edge:bool)->bool{
        if !self.can_move(up){return false;}
        let (index,min,max)=self.bounds();
        let next=if edge{if up{max}else{min}}else if up{index+1}else{index-1};
        if self.high_active{self.high=next;}else{self.low=next;}
        true
    }
    pub(super) fn inspect(self,word:u32)->Field{
        let width=self.high-self.low+1;
        // Shifts are in 0..31 even for a full 32-bit field.
        let local=u32::MAX>>(32-width);
        let unsigned=(word>>self.low)&local;
        let signed=((unsigned<<(32-width)) as i32)>>(32-width);
        Field{mask:local<<self.low,unsigned,signed,width}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn all_inclusive_fields_match_independent_wide_reference(){
        for low in 0..32{
            for high in low..32{
                let range=BitRange{low,high,high_active:true};
                let width=high-low+1;
                let expected_mask=(((1u64<<width)-1)<<low)as u32;
                for word in [0,1,u32::MAX,0x80000000,0x12345678,0xaaaaaaaa,0x55555555]{
                    let unsigned=(word&expected_mask)>>low;
                    let signed=if u64::from(unsigned)&(1u64<<(width-1))!=0{
                        (i64::from(unsigned)-(1i64<<width))as i32
                    }else{unsigned as i32};
                    assert_eq!(range.inspect(word),Field{mask:expected_mask,unsigned,signed,width});
                }
            }
        }
    }
    #[test]
    fn every_endpoint_movement_clamps_without_swapping_or_mutating_word(){
        for index in 0..32{
            let mut range=BitRange::at(index).unwrap();
            assert_eq!(range.endpoints(),(index,index));
            assert!(!range.move_by(false,false)); // high cannot fall below low
            range.move_by(true,true);assert_eq!(range.endpoints(),(index,31));
            assert!(!range.move_by(true,true));
            range.choose(false);range.move_by(false,true);assert_eq!(range.endpoints(),(0,31));
            let original=range;
            assert!(!range.move_by(false,true));assert_eq!(range,original);
            range.move_by(true,true);assert_eq!(range.endpoints(),(31,31));
            assert!(!range.move_by(true,false));
            range.choose(true);assert!(!range.move_by(false,true));
            for _ in 0..32{range.choose(false);range.move_by(false,false);}
            assert_eq!(range.endpoints(),(0,31));
            assert_eq!(range.inspect(0x80000001).signed,-2147483647);
        }
        assert!(BitRange::at(32).is_none());
    }
}

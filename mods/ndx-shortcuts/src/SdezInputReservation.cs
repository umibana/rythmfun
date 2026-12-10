using System.Collections.Generic;
namespace RythmFun.Ndx {
    public static class SdezInputReservation {
        public static void ClearSelect(bool[] anyDown,bool[] anyPush,List<int>[] down,List<int>[] push,long[,] hold,long[,] repeat) {
            down[0].Remove(8);push[0].Remove(8);
            anyDown[0]=down[0].Count!=0;anyPush[0]=push[0].Count!=0;
            hold[0,8]=0;repeat[0,8]=4294967295L;
        }
    }
}

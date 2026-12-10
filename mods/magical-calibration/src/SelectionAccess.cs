namespace RythmFun.MagicalCalibration {
 public static class SelectionAccess {
  public static bool CanOpen(int stage,int subSequence,bool focused,bool secondPlayer) {
   return focused && stage==3 && subSequence>=0 && subSequence<8 && !secondPlayer;
  }
 }
}

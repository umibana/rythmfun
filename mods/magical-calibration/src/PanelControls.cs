namespace RythmFun.MagicalCalibration {
 public enum PanelCommand { None, Previous, Next, Start, Cancel, Close }
 public static class PanelControls {
  // Ring indices are zero based; the measurement button is never a cancel action.
  public static int CancelButton(int measuredButton){return measuredButton==4?5:4;}
  public static PanelCommand Resolve(bool busy,int measuredButton,int ringDown,bool previous,bool next,bool start,bool back) {
   ringDown &= 255;
   if((ringDown&(ringDown-1))!=0)ringDown=0;
   if(back || ringDown==(1<<(busy?CancelButton(measuredButton):4)))return busy?PanelCommand.Cancel:PanelCommand.Close;
   if(busy)return PanelCommand.None;
   if(previous || ringDown==(1<<7))return PanelCommand.Previous;
   if(next || ringDown==1)return PanelCommand.Next;
   if(start || ringDown==(1<<3))return PanelCommand.Start;
   return PanelCommand.None;
  }
 }
}

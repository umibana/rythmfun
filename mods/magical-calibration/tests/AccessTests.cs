using System;
using RythmFun.MagicalCalibration;
class AccessTests {
 static int checks;
 static void Check(bool b,string message){checks++;if(!b)throw new Exception(message);}
 static void Main(){
  Check(SelectionAccess.CanOpen(3,0,true,false),"ordinary music selection opens");
  Check(SelectionAccess.CanOpen(3,1,true,false),"native category song list must open F9");
  Check(SelectionAccess.CanOpen(3,3,true,false),"difficulty selection must open F9");
  Check(SelectionAccess.CanOpen(3,6,true,false),"options still belong to stable selection");
  for(int sub=0;sub<8;sub++)Check(SelectionAccess.CanOpen(3,sub,true,false),"all stable native selection pages supported");
  Check(!SelectionAccess.CanOpen(3,-1,true,false) && !SelectionAccess.CanOpen(3,8,true,false),"invalid selection states denied");
  for(int stage=0;stage<6;stage++)if(stage!=3)Check(!SelectionAccess.CanOpen(stage,0,true,false),"transitions remain blocked");
  Check(!SelectionAccess.CanOpen(3,0,false,false),"background remains blocked");
  Check(!SelectionAccess.CanOpen(3,0,true,true),"two players remain blocked");
  Console.WriteLine("PASS "+checks+" selection access checks");
 }
}

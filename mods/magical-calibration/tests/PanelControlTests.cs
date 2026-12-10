using System;
using RythmFun.MagicalCalibration;
class PanelControlTests {
 static int checks;
 static void Expect(PanelCommand actual,PanelCommand expected,string name){checks++;if(actual!=expected)throw new Exception(name+": "+actual);}
 static PanelCommand Ring(bool busy,int measured,int index){return PanelControls.Resolve(busy,measured,1<<index,false,false,false,false);}
 static void Main(){
  Expect(PanelControls.Resolve(false,3,0,false,false,true,false),PanelCommand.Start,"Enter starts");
  Expect(PanelControls.Resolve(false,3,0,true,false,false,false),PanelCommand.Previous,"left changes measured button");
  Expect(PanelControls.Resolve(false,3,0,false,true,false,false),PanelCommand.Next,"right changes measured button");
  Expect(PanelControls.Resolve(false,3,0,false,false,false,true),PanelCommand.Close,"Backspace closes idle");
  Expect(PanelControls.Resolve(true,3,0,false,false,false,true),PanelCommand.Cancel,"Backspace cancels measurement");
  Expect(PanelControls.Resolve(true,3,0,false,false,true,false),PanelCommand.None,"Enter never cancels active measurement");
  Expect(Ring(false,3,7),PanelCommand.Previous,"ring8 previous");
  Expect(Ring(false,3,0),PanelCommand.Next,"ring1 next");
  Expect(Ring(false,3,3),PanelCommand.Start,"ring4 starts");
  Expect(Ring(false,3,4),PanelCommand.Close,"ring5 closes idle");
  for(int i=0;i<8;i++) {
   Expect(Ring(true,i,i),PanelCommand.None,"measured ring must never navigate or cancel: "+i);
   Expect(Ring(true,i,PanelControls.CancelButton(i)),PanelCommand.Cancel,"dedicated cancellation for target "+i);
  }
  Expect(PanelControls.Resolve(false,3,(1<<3)|(1<<4),false,false,false,false),PanelCommand.None,"multiple ring presses ignored in menu");
  Expect(PanelControls.Resolve(false,3,0,false,false,false,false),PanelCommand.None,"held inputs have no new edge");
  Console.WriteLine("PASS "+checks+" mouse-free panel control checks");
 }
}

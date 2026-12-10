using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using Mono.Cecil;
using Mono.Cecil.Cil;
class PatchMajdata {
    const string Expected="A2B84C3BB1CE9F77094D183227FA83542DDA6AC1D4FBFDB80B51F364478C52E8";
    static string Hash(string path) { using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(File.ReadAllBytes(path))).Replace("-",""); }
    static void Require(bool value,string message) { if(!value)throw new Exception(message); }
    static VariableDefinition Local(MethodDefinition method,Instruction instruction) {
        switch(instruction.OpCode.Code) {
            case Code.Ldloc_0: case Code.Stloc_0:return method.Body.Variables[0];
            case Code.Ldloc_1: case Code.Stloc_1:return method.Body.Variables[1];
            case Code.Ldloc_2: case Code.Stloc_2:return method.Body.Variables[2];
            case Code.Ldloc_3: case Code.Stloc_3:return method.Body.Variables[3];
            case Code.Ldloc: case Code.Ldloc_S: case Code.Stloc: case Code.Stloc_S:return (VariableDefinition)instruction.Operand;
            default:throw new Exception("Expected local access: "+instruction);
        }
    }
    static void Postfix(MethodDefinition method,MethodReference callback) {
        var returns=method.Body.Instructions.Where(i=>i.OpCode==OpCodes.Ret).ToArray();
        Require(returns.Length==1,"Expected one final return: "+method.FullName);
        var ret=returns[0]; Require(ret==method.Body.Instructions.Last(),"Return must be final");
        // Keep original branch targets: the old return becomes the callback entry.
        ret.OpCode=OpCodes.Nop; ret.Operand=null;
        var il=method.Body.GetILProcessor(); il.Append(il.Create(OpCodes.Call,callback)); il.Append(il.Create(OpCodes.Ret));
    }
    static void ExpandBranches(MethodDefinition method) {
        foreach(var instruction in method.Body.Instructions) {
            if(instruction.OpCode.OperandType!=OperandType.ShortInlineBrTarget)continue;
            string name=instruction.OpCode.Name.Substring(0,instruction.OpCode.Name.Length-2);
            instruction.OpCode=typeof(OpCodes).GetFields().Select(f=>f.GetValue(null)).OfType<OpCode>().Single(op=>op.Name==name);
        }
    }
    static void Main(string[] args) {
        Require(args.Length==4,"Usage: PatchMajdata original.dll shortcuts.dll output.dll managed-directory");
        Require(Hash(args[0])==Expected,"Unsupported or already patched Majdata assembly; original SHA256 does not match 2.0.5-209852a");
        var resolver=new DefaultAssemblyResolver();
        resolver.AddSearchDirectory(Path.GetDirectoryName(Path.GetFullPath(args[0])));
        resolver.AddSearchDirectory(Path.GetDirectoryName(Path.GetFullPath(args[1])));
        resolver.AddSearchDirectory(Path.GetFullPath(args[3]));
        using(var assembly=AssemblyDefinition.ReadAssembly(args[0],new ReaderParameters{AssemblyResolver=resolver}))
        using(var plugin=AssemblyDefinition.ReadAssembly(args[1])) {
            var module=assembly.MainModule;
            var adapter=plugin.MainModule.Types.Single(t=>t.FullName=="RythmFun.Ndx.MajdataShortcuts");
            var filter=module.ImportReference(adapter.Methods.Single(m=>m.Name=="FilterButton"));
            var frame=module.ImportReference(adapter.Methods.Single(m=>m.Name=="InputFrame"));
            var gameFrame=module.ImportReference(adapter.Methods.Single(m=>m.Name=="GameFrame"));
            var input=module.Types.Single(t=>t.FullName=="MajdataPlay.IO.InputManager");
            var update=input.Methods.Single(m=>m.Name=="UpdateButtonState");
            var setterCalls=update.Body.Instructions.Where(i=>i.OpCode==OpCodes.Callvirt && ((MethodReference)i.Operand).Name=="set_State").ToArray();
            Require(setterCalls.Length==1,"Expected exactly one button State setter");
            var setter=setterCalls[0]; var value=Local(update,setter.Previous); var button=Local(update,setter.Previous.Previous);
            Require(value.VariableType.FullName=="MajdataPlay.IO.SwitchStatus","Unexpected switch state layout");
            Require(button.VariableType.Name=="Button","Unexpected button local");
            var buttonType=input.NestedTypes.Single(t=>t.Name=="Button");
            var zone=buttonType.Methods.Single(m=>m.Name=="get_Zone");
            var assignment=update.Body.Instructions.Where(i=>i.OpCode.Code.ToString().StartsWith("Stloc") && Local(update,i)==value).ToArray();
            Require(assignment.Length==1,"Expected one current-state assignment");
            var il=update.Body.GetILProcessor(); var at=assignment[0];
            var code=new[]{il.Create(OpCodes.Ldloc,value),il.Create(OpCodes.Ldloc,button),il.Create(OpCodes.Callvirt,zone),il.Create(OpCodes.Call,filter),il.Create(OpCodes.Stloc,value)};
            foreach(var instruction in code){il.InsertAfter(at,instruction);at=instruction;}
            Postfix(input.Methods.Single(m=>m.Name=="OnPreUpdate"),frame);
            var game=module.Types.Single(t=>t.FullName=="MajdataPlay.Scenes.Game.GamePlayManager");
            var gameUpdate=game.Methods.Single(m=>m.Name=="OnUpdate");
            var gameIl=gameUpdate.Body.GetILProcessor(); var first=gameUpdate.Body.Instructions[0];
            gameIl.InsertBefore(first,gameIl.Create(OpCodes.Ldarg_0)); gameIl.InsertBefore(first,gameIl.Create(OpCodes.Call,gameFrame));
            ExpandBranches(update); ExpandBranches(input.Methods.Single(m=>m.Name=="OnPreUpdate")); ExpandBranches(gameUpdate);
            assembly.Write(args[2]);
        }
        using(var verify=AssemblyDefinition.ReadAssembly(args[2])) {
            int calls=verify.MainModule.Types.SelectMany(t=>t.Methods).Where(m=>m.HasBody).SelectMany(m=>m.Body.Instructions)
                .Count(i=>i.Operand is MethodReference && ((MethodReference)i.Operand).DeclaringType.FullName=="RythmFun.Ndx.MajdataShortcuts");
            Require(calls==3,"Patched assembly must contain exactly three shortcut callbacks");
        }
        Console.WriteLine("Verified three callbacks; original unchanged. Patched SHA256 "+Hash(args[2]));
    }
}

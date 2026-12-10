using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
namespace RythmFun.Ndx {
    public static class Runtime {
        public const BindingFlags Flags=BindingFlags.Public|BindingFlags.NonPublic|BindingFlags.Static|BindingFlags.Instance|BindingFlags.FlattenHierarchy;
        static Type application;
        public static Type Find(string name) {
            foreach(var assembly in AppDomain.CurrentDomain.GetAssemblies()) {
                var found=assembly.GetType(name,false); if(found!=null)return found;
            }
            throw new MissingMemberException(name);
        }
        public static object Read(Type type, object instance, string name) {
            var property=type.GetProperty(name,Flags);
            if(property!=null)return property.GetValue(instance,null);
            var field=type.GetField(name,Flags);
            if(field==null)throw new MissingMemberException(type.FullName,name);
            return field.GetValue(instance);
        }
        public static bool Focused {
            get { if(application==null)application=Find("UnityEngine.Application"); return (bool)Read(application,null,"isFocused"); }
        }
        public static void Quit() {
            Log("QUIT requested by auxiliary shortcut");
            if(application==null)application=Find("UnityEngine.Application");
            var quitWithCode=application.GetMethod("Quit",new[]{typeof(int)});
            if(quitWithCode!=null)quitWithCode.Invoke(null,new object[]{0});
            else {
                var quit=application.GetMethod("Quit",Type.EmptyTypes);
                if(quit!=null)quit.Invoke(null,null);
                else { WindowClose.Request(); Log("WM_CLOSE posted to this game's active window"); }
            }
        }
        public static void Log(string text) {
            try { WriteLog(text); } catch { }
        }
        static void WriteLog(string text) {
#if MAJDATA
            foreach(var method in Find("MajdataPlay.Diagnostics.MajDebug").GetMethods()) {
                if(method.Name=="LogInfo" && method.IsGenericMethodDefinition && method.GetParameters().Length==1) {
                    method.MakeGenericMethod(typeof(string)).Invoke(null,new object[]{"[NDXShortcuts] "+text}); return;
                }
            }
#else
            File.AppendAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"RythmFun-NdxShortcuts.log"),DateTime.Now.ToString("s")+" "+text+Environment.NewLine);
#endif
        }
    }
    public sealed class GameTracker {
        readonly WeakReference game=new WeakReference(null);
        long seen;
        public void Observe(object value) { game.Target=value; seen=Stopwatch.GetTimestamp(); }
        public object Current {
            get { return (Stopwatch.GetTimestamp()-seen)/(double)Stopwatch.Frequency < 0.25 ? game.Target : null; }
        }
        public static int Session(object value) { return value==null?0:RuntimeHelpers.GetHashCode(value); }
    }
}


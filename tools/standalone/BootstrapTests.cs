using System;
using System.IO;
class BootstrapTests {
    static void Check(bool ok,string name){if(!ok)throw new Exception(name);}
    static void Main() {
        string root=Path.Combine(Path.GetTempPath(),"rfl-bootstrap-test-"+Guid.NewGuid().ToString("N"));
        byte[] app={1,2,3},dll={4,5,6};
        try {
            string first=Standalone.Prepare(root,app,dll);
            Check(File.ReadAllBytes(first)[1]==2,"native executable extracted intact");
            Check(File.ReadAllBytes(Path.Combine(Path.GetDirectoryName(first),"WebView2Loader.dll"))[1]==5,"loader extracted alongside app");
            Check(Standalone.Prepare(root,app,dll)==first,"same build reuses version folder");
            File.WriteAllBytes(first,new byte[]{9});
            Check(File.ReadAllBytes(Standalone.Prepare(root,app,dll))[1]==2,"corrupted extraction repaired");
            string next=Standalone.Prepare(root,new byte[]{7,8,9},dll);
            Check(next!=first && File.Exists(first),"update preserves old running version");
            Console.WriteLine("PASS: standalone extraction, loader placement, integrity repair and versioned updates");
        } finally {
            // All paths are created beneath this unique fixture directory.
            foreach(string folder in Directory.GetDirectories(root)) {
                foreach(string file in Directory.GetFiles(folder))File.Delete(file);
                Directory.Delete(folder);
            }
            Directory.Delete(root);
        }
    }
}

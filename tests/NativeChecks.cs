// Isolated COM and resource smoke tests for a packaged x86 or x64 DLL.
// No self-registration, activation, key injection or changes to preferences.
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

internal static class NativeChecks
{
    [DllImport("kernel32",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern IntPtr LoadLibraryEx(string file,IntPtr reserved,uint flags);
    [DllImport("kernel32",CharSet=CharSet.Ansi,ExactSpelling=true)]
    static extern IntPtr GetProcAddress(IntPtr dll,string fn);
    [DllImport("kernel32",CharSet=CharSet.Unicode)]
    static extern uint GetModuleFileName(IntPtr dll,StringBuilder name,int length);
    [DllImport("kernel32",CharSet=CharSet.Unicode)]
    static extern IntPtr GetModuleHandle(string file);
    [DllImport("kernel32")] static extern bool FreeLibrary(IntPtr dll);
    [DllImport("user32",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr LoadImage(IntPtr dll,IntPtr id,uint kind,int w,int h,uint flags);
    [DllImport("user32")] static extern bool DestroyIcon(IntPtr icon);
    [DllImport("ole32")] static extern int CoCreateInstance(ref Guid c,IntPtr outer,int context,ref Guid iid,out IntPtr o);
    delegate int GetFactory(ref Guid c,ref Guid iid,out IntPtr f);
    delegate int Create(IntPtr f,IntPtr outer,ref Guid iid,out IntPtr o);
    delegate int GetIcon(IntPtr self,out IntPtr icon);
    delegate int CanUnload();
    delegate uint Version();
    delegate IntPtr New(uint opt,uint mode);
    delegate void Drop(IntPtr instance);
    delegate int Dispatch(IntPtr instance,uint key,uint flags,[Out]ushort[] output,uint cap);

    static T At<T>(IntPtr fn) where T:class
    {
        if(fn==IntPtr.Zero)throw new Exception("Missing native export");
        return (T)(object)Marshal.GetDelegateForFunctionPointer(fn,typeof(T));
    }
    static T Method<T>(IntPtr obj,int n) where T:class
    {
        return At<T>(Marshal.ReadIntPtr(Marshal.ReadIntPtr(obj),n*IntPtr.Size));
    }
    static void Check(int hr){Marshal.ThrowExceptionForHR(hr);}
    static Guid clsid=new Guid("7D7E374D-6D9E-40FB-ADAF-CCD3D1606213");
    static Guid processor=new Guid("6e4e2102-f9cd-433d-b496-303ce03a6507");
    static void Interfaces(IntPtr service)
    {
        foreach(string id in new[]{
            "aa80e7f7-2021-11d2-93e0-0060b067b86e","aa80e7f5-2021-11d2-93e0-0060b067b86e",
            "aa80e80e-2021-11d2-93e0-0060b067b86e","c0f1db0c-3a20-405c-a303-96b6010a885f",
            "4ea48a35-60ae-446f-8fd6-e6a8d82459f7","28c7f1d0-de25-11d2-afdd-00105a2799b5"})
        {
            var guid=new Guid(id);
            IntPtr obj;
            Check(Marshal.QueryInterface(service,ref guid,out obj));
            if(id.StartsWith("28c7")){
                IntPtr icon;
                Check(Method<GetIcon>(obj,10)(obj,out icon));
                if(icon==IntPtr.Zero || !DestroyIcon(icon))throw new Exception("Missing language icon");
            }
            Marshal.Release(obj);
        }
    }
    static void Test(string folder,bool registered)
    {
        string name=IntPtr.Size==8?"Flow64.dll":"Flow32.dll";
        string path=Path.GetFullPath(Path.Combine(folder,name));
        IntPtr svc;
        if(registered)
        {
            Check(CoCreateInstance(ref clsid,IntPtr.Zero,1,ref processor,out svc));
            Interfaces(svc);
            var sb=new StringBuilder(512);
            IntPtr loaded=GetModuleHandle(name);
            if(loaded==IntPtr.Zero || GetModuleFileName(loaded,sb,sb.Capacity)==0 ||
                !String.Equals(path,sb.ToString(),StringComparison.OrdinalIgnoreCase))throw new Exception("Unexpected COM module path");
            Marshal.Release(svc);
        }
        IntPtr mod=LoadLibraryEx(path,IntPtr.Zero,0x900);
        if(mod==IntPtr.Zero)throw new Win32Exception(Marshal.GetLastWin32Error());
        var available=At<CanUnload>(GetProcAddress(mod,"DllCanUnloadNow"));
        if(available()!=0)throw new Exception("Server is still busy");
        var get=At<GetFactory>(GetProcAddress(mod,"DllGetClassObject"));
        var factoryId=new Guid("00000001-0000-0000-C000-000000000046");
        IntPtr factory;
        Check(get(ref clsid,ref factoryId,out factory));
        if(available()!=1)throw new Exception("Class factory was not retained");
        Check(Method<Create>(factory,3)(factory,IntPtr.Zero,ref processor,out svc));
        Marshal.Release(factory);
        if(available()!=1)throw new Exception("Service was not retained");
        Interfaces(svc);
        Marshal.Release(svc);
        if(available()!=0)throw new Exception("Dangling COM reference");
        for(int n=101;n<=104;n++)
        {
            IntPtr icon=LoadImage(mod,(IntPtr)n,1,20,20,0);
            if(icon==IntPtr.Zero || !DestroyIcon(icon))throw new Exception("Missing resource "+n);
        }
        var create=At<New>(GetProcAddress(mod,"FlowCreate"));
        if(At<Version>(GetProcAddress(mod,"FlowVersion"))()!=2)throw new Exception("Incorrect Flow API");
        if(At<Version>(GetProcAddress(mod,"FlowReadMode"))()>3 || GetProcAddress(mod,"FlowSaveMode")==IntPtr.Zero)
            throw new Exception("Language memory API");
        var dispatch=At<Dispatch>(GetProcAddress(mod,"FlowDispatch"));
        var free=At<Drop>(GetProcAddress(mod,"FlowFree"));
        IntPtr engine=create(0,0);
        var buffer=new ushort[8192];
        var output=new StringBuilder();
        foreach(uint key in new uint[]{79,78,70,32,9,9,512,71,73,84,13})
        {
            int len=dispatch(engine,key,0,buffer,8192);
            if(len<0)throw new Exception("Invalid key response");
            var data=new byte[len*2];Buffer.BlockCopy(buffer,0,data,0,data.Length);
            output.Append(Encoding.Unicode.GetString(data).Split('\n')[0].Split('\t')[4]);
        }
        if(output.ToString()!="你好嗎git")throw new Exception("Unexpected text output");
        // Exercise the packaged dictionary, quick pickers and long-index
        // practice command on both architectures. Clipboard entries are samples.
        Func<uint,uint,string[]> keyAction=delegate(uint key,uint flags){
            int len=dispatch(engine,key,flags,buffer,8192);
            if(len<0)throw new Exception("Invalid quick tools response");
            var data=new byte[len*2];
            Buffer.BlockCopy(buffer,0,data,0,data.Length);
            return Encoding.Unicode.GetString(data).Split('\n')[0].Split('\t');
        };
        keyAction(512,0);
        foreach(char ch in "YOU")keyAction(ch,0);
        keyAction(16,0);
        var switched=keyAction(16,32);
        if(switched[0]!="1"||switched[1]!=""||switched[4]!="you")
            throw new Exception("Language switch must keep the original letters");
        foreach(char ch in "GOOGLE")keyAction(ch,0);
        var period=keyAction(0xbe,0);
        if(period[3]!="1"||period[4]!="google."||period[1]!="")
            throw new Exception("A period must stay after the current English word");
        foreach(char ch in "COM")keyAction(ch,0);
        var enter=keyAction(13,0);
        if(enter[3]!="0"||period[4]+enter[4]!="google.com")
            throw new Exception("Enter must leave the full address intact");
        keyAction(512,0);
        foreach(char ch in "ONR")keyAction(ch,0);
        if(keyAction(50,0)[4]!="你")throw new Exception("One-key correction");
        var hk=new StringBuilder();
        foreach(char ch in "GIHAB HQI 11")hk.Append(keyAction(ch,0)[4]);
        if(hk.ToString()!="幫我check下")throw new Exception("Mixed predictions after 你 returned "+hk);
        keyAction(186,2);
        keyAction(50,0);
        if(keyAction(516,0)[4]!="唔該晒！")throw new Exception("Phrases");
        keyAction(186,3);
        if(keyAction(9,0)[4]!="Cangjie Flow")throw new Exception("Sample clipboard");
        keyAction(186,2);
        foreach(char ch in "EHEART")keyAction(ch,0);
        if(keyAction(9,0)[4]!="❤️")throw new Exception("Emoji");
        keyAction(186,2);
        keyAction(51,0);
        keyAction(39,0);
        keyAction(39,0);
        if(keyAction(516,300)[4].Length==0)throw new Exception("Long emoji group");
        free(engine);
        FreeLibrary(mod);
        Console.WriteLine("{0} OK, COM {1}, icons, text, mode, predictions, correction, pickers, unload.",name,registered?"registered":"factory");
    }
    [STAThread]
    static int Main(string[] args)
    {
        try {Test(args[0],args.Length==2 && args[1]=="--registered");return 0;}
        catch(Exception e){Console.Error.WriteLine(e);return 1;}
    }
}

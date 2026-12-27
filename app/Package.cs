using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using Microsoft.Win32;

namespace CangjieFlow
{
    // No archive paths or command lines are supplied by a caller. Each payload
    // is a fixed-size entry from this assembly, with its own integrity check.
    internal static class Package
    {
        internal const string Product="Cangjie Flow · 倉頡";
        internal const string Setup="CangjieFlow-Setup.exe";
        internal const string Settings="CangjieFlow.Settings.exe";
        internal static readonly string[] Payload={"Flow64.dll","Flow32.dll",Settings,"Notices.txt"};
        internal static readonly string Self=Assembly.GetExecutingAssembly().Location;
        internal static readonly string Id=HashOf(Self).Substring(0,16);
        internal static string HashOf(string file)
        {
            using(var stream=File.OpenRead(file))
            using(var sha=SHA256.Create())
                return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","").ToLowerInvariant();
        }
        static Stream Resource(string name)
        {
            var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream(name);
            if(stream==null)throw new InvalidDataException("Missing package data");
            return stream;
        }
        internal static void Extract(string folder)
        {
            using(var manifest=new StreamReader(Resource("manifest"),Encoding.UTF8))
            {
                foreach(var name in Payload)
                {
                    string[] fields=(manifest.ReadLine()??"").Split('\t');
                    if(fields.Length!=3 || fields[0]!=name)throw new InvalidDataException("Unexpected package entry");
                    int size=Int32.Parse(fields[1],CultureInfo.InvariantCulture);
                    if(size<=0||size>104857600)throw new InvalidDataException("Invalid package size");
                    string target=Path.Combine(folder,name);
                    using(var archive=new GZipStream(Resource(name+".gz"),CompressionMode.Decompress))
                    using(var output=new FileStream(target,FileMode.CreateNew,FileAccess.Write,FileShare.None))
                    {
                        var bytes=new byte[65536];
                        int n;
                        while((n=archive.Read(bytes,0,bytes.Length))!=0)
                        {
                            if((size-=n)<0)throw new InvalidDataException("Overlong package entry");
                            output.Write(bytes,0,n);
                        }
                    }
                    if(size!=0 || HashOf(target)!=fields[2])
                        throw new InvalidDataException("Package verification failed for "+name);
                }
                if(manifest.ReadLine()!=null)throw new InvalidDataException("Unexpected package size");
            }
        }
    }

    internal static class Machine
    {
        const string AppClass="{7D7E374D-6D9E-40FB-ADAF-CCD3D1606213}";
        const string Profile="{43F31F03-4F25-4BEF-A9BE-AF79EDCD7458}";
        const string UserId="0x0404:"+AppClass+Profile;
        const string UninstallKey=@"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\CangjieFlow";
        const string ServerKey=@"SOFTWARE\Classes\CLSID\"+AppClass+@"\InprocServer32";
        const string LanguageKey=@"SOFTWARE\Microsoft\CTF\TIP\"+AppClass+@"\LanguageProfile\0x00000404\"+Profile;
        static readonly string Base=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"Cangjie Flow");
        static readonly string Link=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms),"Cangjie Flow Settings.lnk");
        internal static bool Elevated
        {
            get { using(var token=WindowsIdentity.GetCurrent())return new WindowsPrincipal(token).IsInRole(WindowsBuiltInRole.Administrator); }
        }
        [DllImport("input.dll",CharSet=CharSet.Unicode,ExactSpelling=true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        static extern bool InstallLayoutOrTip(string list,uint flags);
        [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
        static extern bool MoveFileEx(string path,string target,uint flags);

        static void RejectLink(string path)
        {
            if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Setup cannot use redirected files or directories.");
        }
        static void CheckDirectory(string folder)
        {
            if(!Regex.IsMatch(Path.GetFileName(folder),@"\Abuild-[a-f0-9]{16}-[a-f0-9]{12}\z") ||
                !String.Equals(Path.GetDirectoryName(Path.GetFullPath(folder)),Base,StringComparison.OrdinalIgnoreCase))
                throw new IOException("The installation location is invalid.");
            RejectLink(Base);
            RejectLink(folder);
        }
        internal static string Current()
        {
            using(var reg=Registry.LocalMachine.OpenSubKey(UninstallKey))
            {
                if(reg==null)return null;
                var folder=reg.GetValue("InstallLocation") as string;
                if(String.IsNullOrEmpty(folder) || !Directory.Exists(folder))return null;
                CheckDirectory(folder);
                return folder;
            }
        }
        static string Q(string path){return "\""+path+"\"";}
        static void Server(string dir,bool x64,bool add)
        {
            CheckDirectory(dir);
            string dll=Path.Combine(dir,x64?"Flow64.dll":"Flow32.dll");
            RejectLink(dll);
            string system=Environment.GetFolderPath(x64?Environment.SpecialFolder.System:Environment.SpecialFolder.SystemX86);
            var start=new ProcessStartInfo(Path.Combine(system,"regsvr32.exe"),(add?"/s ":"/u /s ")+Q(dll)) {
                UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=system,WindowStyle=ProcessWindowStyle.Hidden
            };
            using(var p=Process.Start(start))
            {
                p.WaitForExit();
                if(p.ExitCode!=0)throw new InvalidOperationException("Windows registration failed for "+Path.GetFileName(dll)+" ("+p.ExitCode+")");
            }
        }
        static void VerifyServer(string dir,bool x64)
        {
            using(var root=RegistryKey.OpenBaseKey(RegistryHive.LocalMachine,x64?RegistryView.Registry64:RegistryView.Registry32))
            using(var com=root.OpenSubKey(ServerKey))
            using(var profile=root.OpenSubKey(LanguageKey))
            {
                string dll=Path.Combine(dir,x64?"Flow64.dll":"Flow32.dll");
                if(com==null || !String.Equals(com.GetValue(null) as string,dll,StringComparison.OrdinalIgnoreCase) ||
                    !String.Equals(com.GetValue("ThreadingModel") as string,"Apartment",StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException("COM registration is incomplete.");
                if(profile==null)throw new InvalidOperationException("The Windows input profile is missing.");
            }
        }
        static void Shortcut(string dir)
        {
            if(File.Exists(Link))RejectLink(Link);
            object shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell",true));
            object link=null;
            try
            {
                link=shell.GetType().InvokeMember("CreateShortcut",BindingFlags.InvokeMethod,null,shell,new object[]{Link});
                string file=Path.Combine(dir,Package.Settings);
                var fields=new Dictionary<string,string>{
                    {"TargetPath",file},{"WorkingDirectory",dir},{"Arguments",""},
                    {"IconLocation",file+",0"},{"Description",Package.Product+"  |  Settings"}
                };
                foreach(var pair in fields)
                    link.GetType().InvokeMember(pair.Key,BindingFlags.SetProperty,null,link,new object[]{pair.Value});
                link.GetType().InvokeMember("Save",BindingFlags.InvokeMethod,null,link,null);
            }
            finally
            {
                if(link!=null)Marshal.FinalReleaseComObject(link);
                Marshal.FinalReleaseComObject(shell);
            }
        }
        static void Publish(string dir)
        {
            VerifyServer(dir,true); VerifyServer(dir,false);
            Shortcut(dir);
            string setup=Path.Combine(dir,Package.Setup);
            long bytes=new FileInfo(setup).Length;
            foreach(string name in Package.Payload)bytes+=new FileInfo(Path.Combine(dir,name)).Length;
            using(var key=Registry.LocalMachine.CreateSubKey(UninstallKey))
            {
                key.SetValue("DisplayName",Package.Product);
                key.SetValue("Publisher","Cangjie Flow");
                key.SetValue("DisplayVersion",FileVersionInfo.GetVersionInfo(Path.Combine(dir,Package.Settings)).FileVersion);
                key.SetValue("DisplayIcon",Q(Path.Combine(dir,Package.Settings))+",0");
                key.SetValue("InstallDate",DateTime.Now.ToString("yyyyMMdd",CultureInfo.InvariantCulture));
                key.SetValue("UninstallString",Q(setup)+" /uninstall");
                key.SetValue("NoModify",1,RegistryValueKind.DWord);
                key.SetValue("NoRepair",1,RegistryValueKind.DWord);
                key.SetValue("EstimatedSize",(int)(bytes/1024),RegistryValueKind.DWord);
                key.SetValue("InstallLocation",dir);
            }
        }

        static bool CleanFile(string file)
        {
            if(!File.Exists(file))return false;
            RejectLink(file);
            try {File.Delete(file);return false;}
            catch(IOException) {}
            catch(UnauthorizedAccessException) {}
            if(!MoveFileEx(file,null,4))throw new Win32Exception();
            return true;
        }
        // A loaded IME DLL can stay locked until the last host exits. Schedule
        // only files from this unique version, never a recursive deletion.
        static bool CleanBuild(string dir)
        {
            CheckDirectory(dir);
            bool restart=false;
            foreach(string file in Package.Payload)restart|=CleanFile(Path.Combine(dir,file));
            restart|=CleanFile(Path.Combine(dir,Package.Setup));
            if(!restart && Directory.GetFileSystemEntries(dir).Length==0)Directory.Delete(dir);
            else if(restart)MoveFileEx(dir,null,4);
            return restart;
        }
        static void Unpublish()
        {
            if(File.Exists(Link)){RejectLink(Link);File.Delete(Link);}
            Registry.LocalMachine.DeleteSubKey(UninstallKey,false);
        }
        internal static int Apply(bool remove)
        {
            if(!Environment.Is64BitProcess || !Elevated)return 20;
            // All inputs to the elevated operation come from the package,
            // Windows known folders or its own protected machine registration.
            string previous=null,folder=null;
            int stage=21;
            bool restoring=false;
            try
            {
                previous=Current();
                if(remove)
                {
                    if(previous==null)return 0;
                    stage=36;
                    restoring=true;
                    Server(previous,false,false);Server(previous,true,false);
                    stage=37;
                    Unpublish();
                    restoring=false;
                    stage=38;
                    bool restart=CleanBuild(previous);
                    if(!restart && Directory.GetFileSystemEntries(Base).Length==0)Directory.Delete(Base);
                    return restart?10:0;
                }
                stage=22;
                Directory.CreateDirectory(Base);
                RejectLink(Base);
                folder=Path.Combine(Base,"build-"+Package.Id+"-"+Guid.NewGuid().ToString("N").Substring(0,12));
                Directory.CreateDirectory(folder);
                CheckDirectory(folder);
                stage=23;
                Package.Extract(folder);
                string copy=Path.Combine(folder,Package.Setup);
                File.Copy(Package.Self,copy,false);
                if(Package.HashOf(copy)!=Package.HashOf(Package.Self))throw new InvalidDataException();
                restoring=true;
                stage=24;Server(folder,false,true);
                stage=25;Server(folder,true,true);
                stage=26;Publish(folder);
                restoring=false;
                if(previous!=null)
                {
                    try {if(CleanBuild(previous))return 10;}
                    catch {return 11;}
                }
                return 0;
            }
            catch(Exception e)
            {
                Console.Error.WriteLine("Stage "+stage+" "+e.Message);
                if(restoring)
                {
                    try
                    {
                        if(previous!=null)
                        {
                            Server(previous,false,true);
                            Server(previous,true,true);
                            Publish(previous);
                        }
                        else
                        {
                            Server(folder,true,false);
                            Server(folder,false,false);
                            Unpublish();
                        }
                    }
                    catch {return 39;}
                }
                if(folder!=null && Directory.Exists(folder))try {CleanBuild(folder);}catch {return 39;}
                return stage;
            }
        }
        internal static int Run(bool remove)
        {
            try
            {
                int code;
                if(Elevated)code=Apply(remove);
                else
                {
                    var request=new ProcessStartInfo(Package.Self,remove?"/apply-remove":"/apply-install") {
                        UseShellExecute=true,Verb="runas",WindowStyle=ProcessWindowStyle.Hidden,
                        WorkingDirectory=Environment.GetFolderPath(Environment.SpecialFolder.System)
                    };
                    using(var p=Process.Start(request)){p.WaitForExit();code=p.ExitCode;}
                }
                if(code!=0 && code!=10 && code!=11)return code;
                if(remove)
                {
                    // The machine profile may already have been removed.
                    InstallLayoutOrTip(UserId,1);
                }
                else
                {
                    string dir=Current();
                    if(dir==null)return 27;
                    VerifyServer(dir,true);VerifyServer(dir,false);
                    if(!InstallLayoutOrTip(UserId,0))return 28;
                }
                return code;
            }
            catch(Win32Exception e) {return e.NativeErrorCode==1223?1223:29;}
            catch(Exception error) {Console.Error.WriteLine(error.Message);return 30;}
        }
        internal static int Verify()
        {
            string dir=Current();
            if(dir==null)return 1;
            VerifyServer(dir,true);VerifyServer(dir,false);
            if(!File.Exists(Link))return 2;
            if(Package.HashOf(Package.Self)!=Package.HashOf(Path.Combine(dir,Package.Setup)))return 3;
            using(var manifest=Assembly.GetExecutingAssembly().GetManifestResourceStream("manifest"))
            using(var text=new StreamReader(manifest,Encoding.UTF8))
            {
                foreach(string name in Package.Payload)
                {
                    string[] fields=text.ReadLine().Split('\t');
                    if(fields[0]!=name || Package.HashOf(Path.Combine(dir,name))!=fields[2])return 4;
                }
            }
            Console.WriteLine("Installed at "+dir);
            return 0;
        }
    }
}

using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;

[assembly:AssemblyTitle("Cangjie Flow Setup")]

namespace CangjieFlow
{
    internal sealed class SetupWindow : Shell
    {
        bool remove,busy,exists;
        int outcome=-1;
        SetupWindow(bool uninstall,bool sample)
        {
            remove=uninstall;
            exists=sample?uninstall:Machine.Current()!=null;
            zh=CultureInfo.CurrentUICulture.TwoLetterISOLanguageName=="zh";
            ResizeMode=ResizeMode.CanMinimize;
            Width=Math.Min(608,SystemParameters.WorkArea.Width);
            Height=Math.Min(578,SystemParameters.WorkArea.Height);
            Closing+=delegate(object sender,CancelEventArgs e){e.Cancel=busy;};
            Layout();
        }
        FrameworkElement Detail(string symbol,string title,string note)
        {
            var icon=Box(Glyph(symbol,18,Teal),Tint,10);
            icon.Width=icon.Height=40;
            ((TextBlock)icon.Child).TextAlignment=TextAlignment.Center;
            icon.VerticalAlignment=VerticalAlignment.Center;
            return Gap(Pair(Gap(icon,0,0,15),Stack(Text(title,15,Ink,true),Gap(Text(note,13,Muted),0,4)),false),0,0,0,19);
        }
        string Failure(int code)
        {
            if(code==1223)return T("Administrator approval was cancelled. Setup did not make any changes.","已取消系統管理員授權，未有作出更改。");
            if(code==28)return T("Files are installed. Windows could not add this profile to your keyboard list. Check your Traditional Chinese language options.","檔案已安裝，Windows 未能加入鍵盤。請查看繁體中文的語言選項。");
            if(code==39)return T("The previous state could not be fully restored. Run setup again to repair Cangjie Flow.","未能完全還原。請重新執行安裝程式，修復 Cangjie Flow。");
            if(code==23)return T("The installer failed its file integrity check. Obtain a fresh copy before trying again.","安裝檔案完整性驗證失敗。請重新取得安裝程式。");
            if(code==24||code==25||code==26)return T("Windows could not register the keyboard. Check administrator permissions and try again.","Windows 未能註冊輸入法，請檢查系統管理員權限後重試。");
            return T("Windows could not finish setup. Please check your permissions and try again.","Windows 未能完成安裝。請檢查權限後重試。");
        }

        void Layout()
        {
            Root.Children.Clear();
            Title=Package.Product+T("  |  Setup","  |  安裝");
            bool finished=outcome>=0,ok=outcome==0||outcome==10||outcome==11;
            var grid=new DockPanel {Background=Glass.Enabled?Glass.Light:C(White)};
            var brand=Row(Logo(48),Gap(Stack(Text(Package.Product,22,White,true),
                Gap(Text(T("Windows keyboard    /    0.2.2","Windows 輸入法    /    0.2.2"),13,Pale),0,4)),13));
            var lang=ButtonOf(zh?"English":"繁體中文",delegate {zh=!zh;Layout();},"#264D45",White,null,13);
            lang.VerticalAlignment=VerticalAlignment.Center;
            var header=Box(Pair(brand,lang),Pine,0);
            header.Padding=new Thickness(25,22,25,22);
            DockPanel.SetDock(header,Dock.Top);
            grid.Children.Add(header);

            var details=new StackPanel();
            string title=remove?T("Remove this keyboard?","移除此鍵盤？"):exists?T("Update Cangjie Flow","更新 Cangjie Flow"):T("Install Cangjie Flow","安裝 Cangjie Flow");
            if(busy)title=T("Waiting for Windows…","正在等候 Windows…");
            else if(finished)title=!ok?T("Setup needs attention","未能完成安裝"):remove?T("Keyboard removed","已移除輸入法"):T("Your keyboard is ready","輸入法已準備就緒");
            details.Children.Add(Gap(Text(title,25,Ink,true),0,0,0,21));
            if(busy)
            {
                details.Children.Add(Text(T("Allow Windows to register the keyboard when prompted.","請在 Windows 提示時授權註冊輸入法。"),15,Muted));
                details.Children.Add(Gap(new ProgressBar {IsIndeterminate=true,Height=5,Foreground=C(Teal)},0,23));
            }
            else if(finished)
            {
                if(!ok)
                {
                    details.Children.Add(Text(Failure(outcome),16,Muted));
                    details.Children.Add(Gap(Text(T("Setup code ","安裝代碼 ")+outcome,13,Muted),0,12));
                }
                else if(remove)details.Children.Add(Text(T("Cangjie Flow has been removed. Your other keyboards are still available.","已移除 Cangjie Flow。你可以繼續使用其他輸入法。"),15));
                else
                {
                    details.Children.Add(Detail("\uE765",T("Press Win + Space","按 Win + Space"),T("Select Cangjie Flow · 倉頡 from the keyboard list.","從鍵盤清單選擇 Cangjie Flow · 倉頡。")));
                    details.Children.Add(Detail("\uE8AB",T("Tap Shift to switch languages","按 Shift 切換中英"),T("Look for 中, 简 or EN next to the cursor.","游標旁會出現 中、简 或 EN。")));
                    details.Children.Add(Detail("\uE713",T("Make it yours","自訂鍵盤"),T("Search for Cangjie Flow Settings in Start to edit shortcuts and phrases.","從開始功能表搜尋 Cangjie Flow Settings，即可編輯快捷鍵及常用語。")));
                }
                if(outcome==10)details.Children.Add(Text(T("Windows will finish removing in-use files after a restart.","重新啟動電腦後，Windows 會移除仍在使用的舊檔案。"),13,Muted));
                if(outcome==11)details.Children.Add(Text(T("Some files from a previous installation could not be removed.","部分舊檔案未能移除。"),13,Muted));
            }
            else if(remove)
            {
                details.Children.Add(Detail("\uE765",T("Only Cangjie Flow will be removed","只移除 Cangjie Flow"),T("Other keyboards, Flow settings and saved phrases will be kept.","保留其他鍵盤、Flow 偏好設定及自訂常用語。")));
                details.Children.Add(Detail("\uE7BA",T("Finish typing first","請先完成輸入"),T("Switch to another keyboard with Win + Space before continuing.","繼續前請按 Win + Space 切換到其他鍵盤。")));
            }
            else
            {
                details.Children.Add(Detail("\uE765",T("Cangjie 3, Cangjie 5 and Quick","倉頡三代、五代及速成"),T("Type Traditional or Simplified Chinese. Tap Shift for English.","支援繁簡中文。輕按 Shift 即可切換至英文。")));
                details.Children.Add(Detail("\uE72E",T("Offline suggestions and quick tools","離線聯想及快選工具"),T("Use Ctrl + ; for phrases, emoji and on-demand clipboard access.","按 Ctrl + ; 選取常用語、表情符號或讀取剪貼簿。")));
                details.Children.Add(Detail("\uE8AB",T("Keep your current keyboards","保留現有鍵盤"),T("Choose Flow with Win + Space. Setup keeps your default keyboard.","按 Win + Space 選擇 Flow。安裝程式保留現有預設鍵盤。")));
                details.Children.Add(Gap(Text(T("Windows asks for administrator approval to register the 32-bit and 64-bit text services.","Windows 需要系統管理員授權才能註冊 32 位元和 64 位元的文字服務。"),13,Muted),0,3));
            }

            var buttons=new StackPanel {Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Right};
            var close=ButtonOf(finished?T("Close","關閉"):T("Cancel","取消"),Close,White,Muted,Line);
            close.IsCancel=true;
            close.MinWidth=88;
            close.IsEnabled=!busy;
            buttons.Children.Add(close);
            if(!busy && (!finished || (ok&&!remove) || (!ok&&outcome!=23)))
            {
                string action=finished&&ok?T("Open settings","開啟設定"):finished?T("Try again","再試"):remove?T("Remove","移除"):exists?T("Update","更新"):T("Install","安裝");
                var primary=ButtonOf(action,delegate {
                    if(finished && ok)
                    {
                        string folder=Machine.Current();
                        if(folder!=null)Process.Start(new ProcessStartInfo(Path.Combine(folder,Package.Settings)){
                            WorkingDirectory=folder,UseShellExecute=false,WindowStyle=ProcessWindowStyle.Normal});
                        Close();
                    }
                    else StartInstall();
                },remove?"#9C3934":Teal,White);
                primary.MinWidth=110;
                primary.Height=39;
                buttons.Children.Add(Gap(primary,10));
            }
            var footer=Box(buttons,Paper,0);
            footer.Padding=new Thickness(22,17,22,17);
            DockPanel.SetDock(footer,Dock.Bottom);
            grid.Children.Add(footer);
            var scroll=new ScrollViewer {VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled,
                Content=Gap(details,29,24,29,19)};
            grid.Children.Add(scroll);
            Root.Children.Add(grid);
        }
        void StartInstall()
        {
            if(busy)return;
            busy=true;
            Layout();
            var worker=new Thread(delegate() {
                int exit=Machine.Run(remove);
                Dispatcher.BeginInvoke(DispatcherPriority.Normal,new Action(delegate{outcome=exit;busy=false;Layout();}));
            });
            worker.SetApartmentState(ApartmentState.STA);
            worker.Start();
        }

        [STAThread]
        static int Main(string[] args)
        {
            bool gui=args.Length==0 || (args.Length==1 && args[0]=="/uninstall");
            try
            {
                SafeDllSearch();
                if(!Environment.Is64BitOperatingSystem || !Environment.Is64BitProcess)return 20;
                if(args.Length==1)
                {
                    if(args[0]=="/apply-install" || args[0]=="/apply-remove")
                        return Machine.Apply(args[0]=="/apply-remove");
                    if(args[0]=="/install")return Machine.Run(false);
                    if(args[0]=="--verify")return Machine.Verify();
                }
                if(args.Length==2 && args[0]=="--test-extract" && !Machine.Elevated)
                {
                    string folder=Path.GetFullPath(args[1]);
                    if(Directory.Exists(folder))return 41;
                    Directory.CreateDirectory(folder);
                    Package.Extract(folder);
                    Console.WriteLine("Verified the embedded files.");
                    return 0;
                }
                var app=new Application();
                if(args.Length==2 && args[0]=="--render")
                {
                    foreach(bool tc in new[]{false,true})
                    {
                        var w=new SetupWindow(false,true);
                        w.zh=tc;
                        w.Layout();
                        string root=Path.Combine(args[1],tc?"setup-zh":"setup-en");
                        w.Render(root+".png",592,536);
                        w.outcome=0;
                        w.Layout();
                        w.Render(root+"-done.png",592,536);
                        w.outcome=-1;w.remove=true;
                        w.Layout();
                        w.Render(root+"-remove.png",592,536);
                    }
                    return 0;
                }
                if(!gui)return 40;
                return app.Run(new SetupWindow(args.Length==1,false));
            }
            catch(Exception e)
            {
                if(gui)MessageBox.Show(e.Message,Package.Product,MessageBoxButton.OK,MessageBoxImage.Error);
                else Console.Error.WriteLine(e.ToString());
                return 42;
            }
        }
    }
}

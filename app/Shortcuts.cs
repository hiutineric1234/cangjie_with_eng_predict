using System;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Runtime.InteropServices;
using Microsoft.Win32;

namespace CangjieFlow
{
    internal sealed partial class Settings
    {
        const int BindingCount=9, MenuKey=0, ClipboardKey=1, LanguageKey=6, ScriptKey=7, FirstKey=8;
        const uint OldNoShift=1u<<17;
        [DllImport("Flow64.dll")] static extern int FlowShortcut(uint index,uint binding);
        [DllImport("Flow64.dll")] static extern int FlowSetShortcuts(IntPtr instance,[In] ushort[] keys,uint length);
        readonly string[] hotkeyEnglish={"Quick tools menu","Clipboard","Phrases","Emoji","Symbols","Date & time",
            "Switch Chinese / English","Switch Traditional / Simplified","Choose the first visible item"};
        readonly string[] hotkeyChinese={"快選選單","剪貼簿","常用語","表情符號","常用符號","日期及時間",
            "切換中英文","切換繁簡體","選取本頁第一項"};
        readonly Button[] bindingButtons=new Button[BindingCount];
        ushort[] bindings;
        int recording=-1;
        bool shiftOnly;
        TextBlock captureInfo;

        static ushort[] DefaultBindings()
        {
            var map=new ushort[BindingCount];
            for(uint i=0;i<BindingCount;i++)map[i]=checked((ushort)FlowShortcut(i,UInt32.MaxValue));
            return map;
        }

        static bool ValidBindings(ushort[] map)
        {
            if(map==null || map.Length!=BindingCount)return false;
            for(int i=0;i<map.Length;i++)
            {
                if(FlowShortcut((uint)i,map[i])!=1)return false;
                if(map[i]!=0 && Array.IndexOf(map,map[i])!=i)return false;
            }
            return true;
        }
        bool LoadBindings()
        {
            var map=DefaultBindings();
            if(!preview)
            {
                byte[] data=Registry.GetValue(@"HKEY_CURRENT_USER\"+KeyPath,"Shortcuts",null) as byte[];
                if(data!=null && data.Length==BindingCount*2)
                {
                    Buffer.BlockCopy(data,0,map,0,data.Length);
                    if(!ValidBindings(map))map=DefaultBindings();
                }
            }
            // Honour the former "tap Shift" preference when upgrading.
            if((options&OldNoShift)!=0 && map[LanguageKey]==16)map[LanguageKey]=0;
            bool changed=bindings==null;
            if(!changed)for(int i=0;i<map.Length;i++) changed|=bindings[i]!=map[i];
            bindings=map;
            return changed;
        }

        string BindingName(int id){return T(hotkeyEnglish[id],hotkeyChinese[id]);}
        string BindingText(int id){return LabelFor(bindings[id]);}
        string LabelFor(ushort value)
        {
            if(value==0)return T("Unassigned","未設定");
            if(value==16)return "Shift";
            int key=value&255;
            string name;
            switch(key)
            {
                case 9:name="Tab";break;
                case 32:name="Space";break;
                case 0xba:name=";";break;
                case 0xbb:name="=";break;
                case 0xbc:name=",";break;
                case 0xbd:name="-";break;
                case 0xbe:name=".";break;
                case 0xbf:name="/";break;
                case 0xc0:name="\u0060";break;
                case 0xdb:name="[";break;
                case 0xdc:name="\\";break;
                case 0xdd:name="]";break;
                case 0xde:name="'";break;
                default:
                    name=(key>=48&&key<=57 || key>=65&&key<=90)?((char)key).ToString():
                        KeyInterop.KeyFromVirtualKey(key).ToString();
                    break;
            }
            return ((value&512)!=0?"Ctrl + ":"")+((value&1024)!=0?"Alt + ":"")+
                ((value&256)!=0?"Shift + ":"")+name;
        }

        bool StoreBindings(ushort[] map)
        {
            if(!ValidBindings(map))return false;
            if(!preview)
            {
                try
                {
                    using(var key=Registry.CurrentUser.CreateSubKey(KeyPath))
                    {
                        var bytes=new byte[BindingCount*2];
                        Buffer.BlockCopy(map,0,bytes,0,bytes.Length);
                        key.SetValue("Shortcuts",bytes,RegistryValueKind.Binary);
                        uint current=Read("Options",options);
                        if((current&OldNoShift)!=0)
                            key.SetValue("Options",unchecked((int)(current&~OldNoShift)),RegistryValueKind.DWord);
                    }
                }
                catch(Exception ex)
                {
                    MessageBox.Show(this,T("Unable to save shortcuts. ","未能儲存快捷鍵。")+ex.Message,
                        Product,MessageBoxButton.OK,MessageBoxImage.Error);
                    return false;
                }
            }
            bindings=map;
            options&=~OldNoShift;
            return true;
        }

        string CaptureHelp()
        {
            return T("Click a shortcut and press new keys. Backspace clears it. Esc cancels.",
                     "點選快捷鍵後按下新組合。按退格鍵清除，Esc 取消。");
        }
        void CaptureMessage(string text,bool error=false)
        {
            if(captureInfo==null)return;
            captureInfo.Text=text;
            captureInfo.Foreground=C(error?"#AD3521":Teal);
        }
        void StopRecording()
        {
            if(recording<0)return;
            int id=recording;
            recording=-1;
            shiftOnly=false;
            var button=bindingButtons[id];
            button.Content=BindingText(id);
            button.Background=C("#EDF5F2");
            button.Foreground=C(Teal);
            CaptureMessage(CaptureHelp());
        }
        void Record(int id)
        {
            StopRecording();
            recording=id;
            var button=bindingButtons[id];
            button.Focus();
            button.Content=T("Press keys…","請按下按鍵…");
            button.Background=C(Teal);
            button.Foreground=C(White);
            CaptureMessage(T("Use Ctrl or Alt with a key, or a function key. Esc cancels.",
                             "按 Ctrl 或 Alt 配合其他按鍵，或按功能鍵。Esc 取消。"));
        }
        bool Assign(int id,ushort value)
        {
            if(FlowShortcut((uint)id,value)!=1)
            {
                CaptureMessage(T("Choose Ctrl or Alt with a letter, number or symbol, or use F1–F24.",
                                 "請使用 Ctrl 或 Alt 加字母、數字或符號，或使用 F1 至 F24。"),true);
                return false;
            }
            int conflict=Array.IndexOf(bindings,value);
            if(value!=0 && conflict>=0 && conflict!=id)
            {
                CaptureMessage(T("Already used for “","這組快捷鍵已用於「")+BindingName(conflict)+
                    T("”. Clear that shortcut first.","」。請先清除原來的快捷鍵。"),true);
                return false;
            }
            var updated=(ushort[])bindings.Clone();
            updated[id]=value;
            if(!StoreBindings(updated))return false;
            StopRecording();
            ShowPage(Shortcuts,true);
            return true;
        }

        void RecordKey(object sender,KeyEventArgs ev)
        {
            if(recording<0)return;
            ev.Handled=true;
            Key key=ev.Key==Key.System?ev.SystemKey:ev.Key;
            var mods=Keyboard.Modifiers;
            bool shift=key==Key.LeftShift || key==Key.RightShift;
            if(ev.IsUp)
            {
                if(shift && shiftOnly && recording==LanguageKey && mods==ModifierKeys.None)
                    Assign(LanguageKey,16);
                if(shift)shiftOnly=false;
                return;
            }
            if(ev.IsRepeat)return;
            shiftOnly=shift && (mods&~ModifierKeys.Shift)==0;
            if(key==Key.Escape){StopRecording();return;}
            if(key==Key.Back && mods==ModifierKeys.None){Assign(recording,0);return;}
            if(shift || key==Key.LeftCtrl || key==Key.RightCtrl || key==Key.LeftAlt || key==Key.RightAlt)return;
            if((mods&ModifierKeys.Windows)!=0 ||
                (mods&ModifierKeys.Control)!=0 && Keyboard.IsKeyDown(Key.RightAlt))
            {
                CaptureMessage(T("Choose a shortcut without Win or AltGr.","請使用不含 Win 或 AltGr 的快捷鍵。"),true);
                return;
            }
            int k=KeyInterop.VirtualKeyFromKey(key);
            if(k<=0 || k>255)return;
            ushort binding=(ushort)(k|((mods&ModifierKeys.Shift)!=0?256:0)|
                ((mods&ModifierKeys.Control)!=0?512:0)|((mods&ModifierKeys.Alt)!=0?1024:0));
            Assign(recording,binding);
        }

        void ShortcutGroup(string heading,params int[] ids)
        {
            body.Children.Add(Gap(Text(heading,13,Muted,true),2,13,0,6));
            var rows=new StackPanel();
            foreach(int n in ids)
            {
                int id=n;
                var name=Text(BindingName(id),14,Ink,true);
                var shortcut=ButtonOf(BindingText(id),delegate {Record(id);},"#EDF5F2",Teal,null,13);
                shortcut.MinHeight=30;
                shortcut.MinWidth=163;
                shortcut.Padding=new Thickness(8,4,8,5);
                shortcut.ToolTip=T("Change shortcut","修改快捷鍵");
                AutomationProperties.SetName(shortcut,BindingName(id)+"   "+BindingText(id));
                bindingButtons[id]=shortcut;
                var clear=ButtonOf("×",delegate{Assign(id,0);},White,Muted,null,18);
                clear.Padding=new Thickness(8,0,8,2);
                clear.MinHeight=30;
                clear.IsEnabled=bindings[id]!=0;
                clear.ToolTip=T("Clear shortcut","清除快捷鍵");
                AutomationProperties.SetName(clear,T("Clear ","清除")+BindingName(id));
                if(rows.Children.Count!=0)rows.Children.Add(Rule(16,16));
                rows.Children.Add(Gap(Pair(Gap(name,0,0,8),Row(shortcut,Gap(clear,8))),17,5,12,5));
            }
            body.Children.Add(Box(rows,White,13,Line));
        }

        void ShortcutsPage()
        {
            captureInfo=Text(CaptureHelp(),13,Teal,true);
            var reset=ButtonOf(T("Reset shortcuts","還原快捷鍵"),delegate {
                if(StoreBindings(DefaultBindings()))ShowPage(Shortcuts,true);
            },White,Teal,Line,13);
            var banner=Box(Pair(Gap(captureInfo,0,0,9),reset),Tint);
            banner.Padding=new Thickness(13,8,10,8);
            body.Children.Add(Gap(banner,0,10));
            ShortcutGroup(T("Typing","輸入方式"),LanguageKey,ScriptKey,FirstKey);
            ShortcutGroup(T("Quick tools","快選工具"),MenuKey,ClipboardKey,2,3,4,5);
            Note(T("Shortcuts apply only when Flow is active. Some apps use the same keys. Clear a shortcut to give it back to the app.",
                   "只在使用 Flow 時生效。如快捷鍵與其他程式重複，可清除設定，交回程式使用。"));
        }
    }
}

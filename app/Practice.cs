using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Documents;
using System.Windows.Media;

namespace CangjieFlow
{
    internal sealed partial class Settings
    {
        [DllImport("Flow64.dll")] static extern IntPtr FlowCreate(uint options,uint mode);
        [DllImport("Flow64.dll")] static extern void FlowFree(IntPtr engine);
        [DllImport("Flow64.dll")] static extern int FlowDispatch(IntPtr engine,uint key,uint flags,[Out] ushort[] output,uint capacity);
        [DllImport("Flow64.dll")] static extern uint FlowVersion();
        readonly ushort[] buffer=new ushort[8192];
        IntPtr engine;
        uint trialMode;
        string written="",raw="";
        string toolTitle="";
        int selected,count;
        readonly List<string[]> items=new List<string[]>();
        Border field;
        TextBlock result,kind;
        StackPanel results;
        Button languageButton,scriptButton;
        void DisposePractice()
        {
            if(engine!=IntPtr.Zero)FlowFree(engine);
            engine=IntPtr.Zero;
            written=raw=toolTitle=String.Empty;
            items.Clear();
            Array.Clear(buffer,0,buffer.Length);
            selected=count=0;
        }
        void BeginPractice(uint opts,uint lang,bool defaults=false)
        {
            DisposePractice();
            if(FlowVersion()!=2)throw new InvalidOperationException("The keyboard and settings versions differ.");
            engine=FlowCreate(opts,lang);
            if(engine==IntPtr.Zero)throw new InvalidOperationException("Could not open Flow64.dll.");
            if(!defaults && FlowSetShortcuts(engine,bindings,BindingCount)!=1)
                throw new InvalidOperationException("Invalid shortcuts.");
            Dispatch(0);
        }
        bool Dispatch(uint key,uint flags=0)
        {
            int n=FlowDispatch(engine,key,flags,buffer,(uint)buffer.Length);
            if(n<0)throw new InvalidDataException("FlowDispatch returned "+n);
            string[] lines=System.Text.Encoding.Unicode.GetString(ToBytes(n)).Split('\n');
            string[] header=lines[0].Split('\t');
            trialMode=UInt32.Parse(header[0]); raw=header[1];
            selected=Int32.Parse(header[2]); bool eaten=header[3]=="1";
            written+=header[4];
            count=Int32.Parse(header[5]);
            toolTitle=header[7];
            items.Clear();
            for(int i=1;i<lines.Length;i++)
                if(lines[i].Length!=0)items.Add(lines[i].Split('\t'));
            return eaten;
        }
        byte[] ToBytes(int length)
        {
            var bytes=new byte[length*2];
            Buffer.BlockCopy(buffer,0,bytes,0,bytes.Length);
            return bytes;
        }
        void PressText(string value)
        {
            foreach(char ch in value)
            {
                uint key=(uint)Char.ToUpperInvariant(ch);
                if(!Dispatch(key))written+=ch;
                Dispatch(key,32);
            }
        }
        void Example(int demo)
        {
            // Samples intentionally use fixed defaults so the shortcut examples
            // can always be tried, including with predictions switched off.
            BeginPractice(0,(mode&2)|(demo==2||demo==3?1u:0u),true);
            if(demo==0)PressText("on");
            if(demo==1)PressText("onf ");
            if(demo==2)PressText("git");
            if(demo==3)PressText("simlar");
            if(demo==4)PressText("onr");
            if(demo==5)Dispatch(0xba,2);
            PaintTrial();
            field.Focus();
        }
        void TrialAction(uint command,uint flags=0)
        {
            if(command==514)BeginPractice(options,mode);
            else Dispatch(command,flags);
            PaintTrial();
            field.Focus();
        }
        void PracticePage()
        {
            if(engine==IntPtr.Zero)BeginPractice(options,mode);
            languageButton=ButtonOf("EN",delegate {TrialAction(512);},Teal,White);
            scriptButton=ButtonOf("繁體",delegate {TrialAction(513);},Paper,Teal,Line);
            var clear=ButtonOf(T("Clear & reset","清除並重設"),delegate{TrialAction(514);},White,Muted,Line,13);
            var tools=Pair(Row(languageButton,Gap(scriptButton,8),Gap(KeyCap(BindingText(LanguageKey)),14),
                 Gap(Text(T("Switch language","切換中英"),13,Muted),7)),clear);
            result=Text("",22,Ink);
            result.LineHeight=33;
            field=Gap(Box(result,"#F7FBF9",10,"#A3D3C2"),0,14,0,10);
            field.Padding=new Thickness(14,9,14,9);
            field.MinHeight=78;
            field.Focusable=true;
            field.Cursor=Cursors.IBeam;
            field.GotKeyboardFocus+=delegate{field.BorderBrush=C(Teal);PaintTrial();};
            field.LostKeyboardFocus+=delegate {
                field.BorderBrush=C("#A3D3C2");
                if(engine!=IntPtr.Zero) {Dispatch(17);PaintTrial();}
            };
            field.PreviewMouseLeftButtonDown+=delegate{field.Focus();};
            field.PreviewKeyDown+=TrialKey;
            field.PreviewKeyUp+=TrialKey;
            AutomationProperties.SetName(field,T("Practice typing","試打區"));
            kind=Text("",13,Muted,true);
            results=new StackPanel();
            var panel=Stack(tools,field,Gap(kind,1,0,0,5),results);
            Group(null,panel);
            body.Children.Add(Gap(Text(T("Try an example with default settings","以預設設定試試以下例子"),13,Muted,true),2,18,0,8));
            var grid=new UniformGrid {Columns=2};
            string[] examples={T("on    ·    Find 你","on    ·    預測「你」"),T("你    →    好    →    嗎","你    →    好    →    嗎"),
                T("git    +    Enter","git    +    Enter"),T("simlar    +    Tab","simlar    +    Tab"),
                T("onr    →    你  ≈  ONF","onr    →    你  ≈  ONF"),T("Ctrl + ;    ·    Quick tools","Ctrl + ;    ·    快選工具")};
            for(int i=0;i<examples.Length;i++)
            {
                int j=i;
                grid.Children.Add(Gap(ButtonOf(examples[i],delegate{Example(j);},White,Teal,Line),i%2==0?0:4,0,i%2==0?4:0,7));
            }
            body.Children.Add(grid);
            Note(T("Clear & reset restores your shortcuts after an example. Practice uses sample clipboard text and built-in phrases.",
                "試用例子後，按「清除並重設」載入你的快捷鍵。試打區只使用剪貼簿範例和內置常用語。"));
            PaintTrial();
            field.Loaded+=delegate{if(page==Practice)field.Focus();};
        }

        void PaintTrial()
        {
            bool en=(trialMode&1)!=0,simplified=(trialMode&2)!=0;
            string accent=en?Blue:Teal;
            languageButton.Content=en?T("EN   English","EN   英文"):T("中   Chinese","中   中文");
            languageButton.Background=C(accent);
            scriptButton.Content=simplified?"简体":"繁體";
            scriptButton.IsEnabled=!en;
            string last=written;
            if(last.Length>90) {
                int start=last.Length-90;
                if(Char.IsLowSurrogate(last[start]))start++;
                last="…"+last.Substring(start).TrimStart('\n');
            }
            int split=last.LastIndexOf('\n',Math.Max(0,last.Length-2));
            if(last.Length>0 && split>=0)last=last.Substring(split+1);
            result.Inlines.Clear();
            result.Inlines.Add(new Run(last));
            result.Inlines.Add(new Run(raw){Foreground=C(accent),TextDecorations=TextDecorations.Underline});
            if(field.IsKeyboardFocused)result.Inlines.Add(new Run("│"){Foreground=C(accent)});
            if(written.Length==0 && raw.Length==0)
                result.Inlines.Add(new Run(T("Type here…","在這裏試打…")){Foreground=C(Muted),FontSize=17});
            kind.Text=(toolTitle!=""?toolTitle+(count==0?T("    No matches","    沒有結果"):""):
                count==0?T("Suggestions will appear here","候選字會在這裏顯示"):
                raw==""?T("Next suggestions","聯想字"):T("Suggestions","候選字"))+
                (count>8?"    "+(1+selected/8)+" / "+((count+7)/8):"");
            results.Children.Clear();
            if(count==0)return;
            var candidates=new UniformGrid {Columns=2};
            for(int n=0;n<items.Count;n++)
            {
                int index=selected/8*8+n;
                bool active=index==selected;
                string[] item=items[n];
                string detail=item.Length>1?item[1]:"";
                if(zh)
                {
                    if(detail=="Fix")detail="修正";
                    if(detail=="Typed")detail="原文";
                    if(detail=="Next")detail="聯想";
                }
                var num=Text((n+1).ToString(),12,Muted);
                num.Width=23;
                var word=Text(item[0],16,active?accent:Ink,true);
                word.TextWrapping=TextWrapping.NoWrap;word.TextTrimming=TextTrimming.CharacterEllipsis;
                var hint=Text(detail,12,Muted);
                hint.MaxWidth=113;
                hint.TextWrapping=TextWrapping.NoWrap;hint.TextTrimming=TextTrimming.CharacterEllipsis;
                var cell=Pair(Pair(num,word,false),Gap(hint,6));
                var b=ButtonOf(cell,delegate{TrialAction(516,(uint)index);},active?(en?"#E7EFFD":Tint):White);
                b.Focusable=false;
                b.Padding=new Thickness(10,5,10,6);
                b.HorizontalContentAlignment=HorizontalAlignment.Stretch;
                b.ToolTip=item[0]+"   "+detail;
                AutomationProperties.SetName(b,(n+1)+" "+item[0]+" "+detail);
                candidates.Children.Add(Gap(b,0,1,4,1));
            }
            results.Children.Add(candidates);
        }
        void TrialKey(object sender,KeyEventArgs a)
        {
            Key key=a.Key==Key.System?a.SystemKey:a.Key;
            uint k=(uint)KeyInterop.VirtualKeyFromKey(key);
            if(k==0 || k>255 || engine==IntPtr.Zero)return;
            ModifierKeys m=Keyboard.Modifiers;
            uint flags=((m&ModifierKeys.Shift)!=0?1u:0u)|((m&ModifierKeys.Control)!=0?2u:0u)|
                ((m&ModifierKeys.Alt)!=0?4u:0u)|((m&ModifierKeys.Windows)!=0?8u:0u)|
                (Keyboard.IsKeyToggled(Key.CapsLock)?16u:0u)|(a.IsUp?32u:0u)|(a.IsRepeat?64u:0u);
            if((flags&6)==6 && Keyboard.IsKeyDown(Key.RightAlt))flags|=128;
            bool eaten=Dispatch(k,flags);
            if(!eaten && a.IsDown && (flags&14)==0)
            {
                if(k==8 && written.Length>0)
                {
                    int[] at=StringInfo.ParseCombiningCharacters(written);
                    written=written.Substring(0,at[at.Length-1]);
                    eaten=true;
                }
                else if(k==13){written+="\n";eaten=true;}
                else if(k==32){written+=" ";eaten=true;}
                else if(k>=65 && k<=90){written+=(char)(((flags&1)!=0 ^ (flags&16)!=0)?k:k+32);eaten=true;}
                else
                {
                    const string codes="0123456789\u00ba\u00bb\u00bc\u00bd\u00be\u00bf\u00c0\u00db\u00dc\u00dd\u00de";
                    int j=codes.IndexOf((char)k);
                    if(j>=0)
                    {
                        string keys=(flags&1)!=0?")!@#$%^&*(:+<_>?~{|}\"":"0123456789;=,-./\u0060[\\]'";
                        written+=keys[j];
                        eaten=true;
                    }
                }
            }
            if(written.Length>1024)written=written.Substring(Char.IsLowSurrogate(written[512])?513:512);
            if(eaten)a.Handled=true;
            if(eaten||a.IsDown)PaintTrial();
        }
        void SelfTest()
        {
            ShowPage(Practice);
            Example(0);
            if(raw!="on"||items.FindIndex(i=>i[0]=="你")<0)throw new Exception("Cangjie preview failed");
            Example(1);
            if(written!="你"||items[0][0]!="好")throw new Exception("Follow-up failed");
            TrialAction(256);TrialAction(9);
            if(written!="你好嗎")throw new Exception("Choice failed");
            Example(2);
            if(Dispatch(13)||written!="git")throw new Exception("Enter failed");
            Example(3);
            if(!Dispatch(9)||written!="similar ")throw new Exception("Tab failed");
            TrialAction(512);
            if(trialMode!=0)throw new Exception("Language mode failed");
            TrialAction(513);
            PressText("oiar grmbc ");
            if(written!="similar 仓颉")throw new Exception("Conversion failed");
            BeginPractice(0,0,true);
            PressText("you");
            Dispatch(16);
            if(!Dispatch(16,32)||trialMode!=1||written!="you"||raw!=""||items.Count!=0)
                throw new Exception("Shift must keep the letters and switch to English");
            BeginPractice(0,1,true);
            PressText("google");
            if(!Dispatch(0xbe)||written!="google."||raw!="")throw new Exception("Period ordering failed");
            PressText("com");
            if(Dispatch(13)||written!="google.com")throw new Exception("Address entry failed");
            Example(4);
            if(items[1][0]!="你" || !items[1][1].Contains("ONF"))throw new Exception("Cangjie recovery failed");
            TrialAction(516,1);
            if(written!="你")throw new Exception("Explicit correction failed");
            Example(5);
            if(toolTitle.Length==0 || items.Count!=5)throw new Exception("Tools failed");
            TrialAction(516,0);
            if(items[0][0]!="Cangjie Flow")throw new Exception("Sample clipboard failed");
            TrialAction(9);
            if(written!="Cangjie Flow")throw new Exception("Sample paste failed");
            ShowPage(QuickTools);
            phraseBox.Text="常用句\r\n常用句\r\nSecond";
            if(!savePhrases.IsEnabled)throw new Exception("Phrase editing failed");
            StorePhrases();
            if(savedPhrases!="常用句\r\nSecond")throw new Exception("Phrase list failed");
            phraseBox.Text=new String('a',121);
            if(savePhrases.IsEnabled)throw new Exception("Length validation failed");
            phraseBox.Text="";
            StorePhrases();
            for(int i=1;i<=5;i++)
            {
                PreviewTool(i);
                if(toolTitle=="" || items.Count==0)throw new Exception("Picker preview failed");
                if(i==3){
                    PressText("heart");
                    TrialAction(516,0);
                    if(written!="❤️")throw new Exception("Emoji failed");
                }
                ShowPage(QuickTools);
            }
            ShowPage(Shortcuts);
            Record(3);
            if(Assign(3,bindings[2]))throw new Exception("Conflicting shortcuts accepted");
            if(Assign(3,(ushort)'A'))throw new Exception("Unmodified text shortcut accepted");
            if(!Assign(3,0x71))throw new Exception("F2 key not saved");
            if(!Assign(LanguageKey,0x24c) || !Assign(FirstKey,0x72))throw new Exception("Binding changes failed");
            ShowPage(Practice);
            if(Dispatch(69,6))throw new Exception("Old emoji key still active");
            if(!Dispatch(0x71) || items[0][0]!="😂")throw new Exception("Remapped picker key failed");
            if(!Dispatch(0x72) || written!="😂")throw new Exception("Remapped first item failed");
            if(!Dispatch(76,2) || trialMode!=1)throw new Exception("Remapped language key failed");
            ShowPage(Shortcuts);
            if(!Assign(3,0) || bindings[3]!=0)throw new Exception("Clearing binding failed");
            if(!StoreBindings(DefaultBindings()))throw new Exception("Resetting bindings failed");
            ShowPage(Typing);
            Change(1,1,true);
            Change(3,2);
            if(mode!=1||options!=2)throw new Exception("Settings failed");
            mode=options=0;
        }
    }
}

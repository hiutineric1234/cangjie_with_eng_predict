using System;
using System.IO;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Automation;
using Microsoft.Win32;

[assembly:System.Reflection.AssemblyTitle("Cangjie Flow Settings")]

namespace CangjieFlow
{
    internal sealed partial class Settings : Shell
    {
        const string KeyPath=@"Software\CangjieFlow";
        [DllImport("Flow64.dll")] static extern uint FlowReadMode();
        [DllImport("Flow64.dll")] static extern int FlowSaveMode(uint value);
        const string Product="Cangjie Flow · 倉頡";
        const string InstallKey=@"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\CangjieFlow";
        const int Typing=0,Chinese=1,English=2,Appearance=3,Compatibility=4,Shortcuts=5,QuickTools=6,Practice=7,Guide=8;
        readonly bool preview;
        bool installed;
        uint options,mode;
        int page;
        StackPanel body;
        ScrollViewer scroll;
        TextBlock status;
        readonly string[] enNames={"Typing","Chinese","English","Appearance","Compatibility","Shortcuts","Quick tools","Try typing","Quick guide"};
        readonly string[] zhNames={"輸入設定","中文","英文","外觀","相容模式","快捷鍵","快選工具","試打區","快速指南"};
        readonly string[] glyphs={"\uE765","\uE8C1","\uE8D2","\uE790","\uE7FC","\uE92E","\uECA5","\uE70F","\uE82D"};
        readonly string[] enSub={
            "Choose how you switch languages and write Chinese.",
            "Choose what appears as you build a character or phrase.",
            "Suggestions change your spelling only when you select one.",
            "Personalize the candidate window and its mode indicator.",
            "Choose where unfinished Cangjie codes appear in other apps.",
            "Choose your own keys for typing and each quick tool.",
            "Open the menu from the four squares in the candidate window.",
            "Practice with the offline engine. Changes here stay in this window.",
            "Use the keyboard in Windows and keep your other keyboards available."};
        readonly string[] zhSub={
            "選擇中英切換方式、中文輸入法和輸出字體。",
            "設定輸入倉頡碼和選字後顯示的建議。",
            "只有主動選取建議時才會更改拼字。",
            "調整候選視窗及中英文模式提示。",
            "選擇在其他程式輸入倉頡碼時，如何顯示未完成的輸入。",
            "自訂切換中英、選字及每項快選工具的按鍵。",
            "點選候選視窗右上角的四格圖示，即可開啟快選選單。",
            "使用離線引擎試打。這裏的切換只影響試打區。",
            "在 Windows 使用倉頡，亦可隨時切回其他鍵盤。"};

        static uint Read(string name,uint fallback)
        {
            object result=Registry.GetValue(@"HKEY_CURRENT_USER\"+KeyPath,name,null);
            return result is int ? unchecked((uint)(int)result) : fallback;
        }
        void Save(string name,uint n)
        {
            if(preview)return;
            try
            {
                if(name=="Mode")
                {
                    if(FlowSaveMode(n)!=1)throw new IOException(T("Windows could not save the language.","Windows 未能儲存輸入模式。"));
                }
                else
                {
                    using(var key=Registry.CurrentUser.CreateSubKey(KeyPath))
                        key.SetValue(name,unchecked((int)n),RegistryValueKind.DWord);
                }
                if(status!=null)status.Text=T("Saved","已儲存");
            }
            catch(Exception ex)
            {
                MessageBox.Show(this,T("Unable to save settings. ","未能儲存設定。")+ex.Message,Product,MessageBoxButton.OK,MessageBoxImage.Error);
                Load();
            }
        }
        bool Load()
        {
            if(preview){if(bindings==null)LoadBindings();return false;}
            uint old=options,oldMode=mode;
            bool wasZh=zh;
            options=Read("Options",0);
            mode=FlowReadMode();
            zh=Read("ChineseUI",CultureInfo.CurrentUICulture.TwoLetterISOLanguageName=="zh"?1u:0u)!=0;
            using(var key=Registry.LocalMachine.OpenSubKey(InstallKey))installed=key!=null;
            bool keysChanged=LoadBindings();
            return old!=options || oldMode!=mode || zh!=wasZh || keysChanged;
        }
        void Change(uint mask,uint value,bool isMode=false)
        {
            if(isMode)
            {
                uint current=preview?mode:FlowReadMode();
                mode=(current & ~mask) | (value & mask);
                Save("Mode",mode);
            }
            else
            {
                uint current=preview?options:Read("Options",options);
                options=(current & ~mask) | (value & mask);
                Save("Options",options);
            }
            ShowPage(page,true);
        }

        Settings(bool isPreview,int first)
        {
            preview=isPreview;
            Width=Math.Min(984,SystemParameters.WorkArea.Width);
            Height=Math.Min(736,SystemParameters.WorkArea.Height);
            MinWidth=Math.Min(820,SystemParameters.WorkArea.Width);
            MinHeight=Math.Min(518,SystemParameters.WorkArea.Height);
            Load();
            ShowPage(first);
            PreviewKeyDown+=RecordKey;
            PreviewKeyUp+=RecordKey;
            PreviewMouseDown+=delegate{StopRecording();};
            Deactivated+=delegate {StopRecording();};
            Activated+=delegate {if(Load() && page!=Practice)ShowPage(page,true);};
            Closed+=delegate {DisposePractice();};
        }

        FrameworkElement Sidebar()
        {
            var nav=new DockPanel {Background=Glass.Enabled?Glass.Side:C(Pine),Width=214,LastChildFill=true};
            var brand=Gap(Row(Logo(42),Gap(Stack(Text("Cangjie Flow",19,White,true),
                Gap(Text("倉頡  /  WINDOWS",11,Pale,true),0,3)),11)),19,28,8,31);
            DockPanel.SetDock(brand,Dock.Top);
            nav.Children.Add(brand);
            var foot=new StackPanel();
            foot.Children.Add(Gap(Text(T("Settings language","介面語言"),12,Pale),4,0,0,8));
            var langs=new UniformGrid {Columns=2};
            for(int i=0;i<2;i++)
            {
                bool tc=i==1,active=tc==zh;
                var b=ButtonOf(tc?"繁體中文":"English",delegate {
                    zh=tc;Save("ChineseUI",tc?1u:0u);ShowPage(page,true);
                },active?"#31534C":"#0D2522",active?White:Pale,null,13);
                b.Padding=new Thickness(5,5,5,6);
                langs.Children.Add(b);
            }
            var selector=Box(langs,"#0D2522",10);
            selector.Padding=new Thickness(3);
            foot.Children.Add(selector);
            foot.Children.Add(Gap(Text("Cangjie Flow   0.2.2",12,Pale),5,16));
            Gap(foot,17,0,17,19);
            DockPanel.SetDock(foot,Dock.Bottom);
            nav.Children.Add(foot);
            var links=new StackPanel();
            links.Children.Add(Gap(Text(T("PREFERENCES","偏好設定"),11,Pale,true),27,0,0,8));
            for(int i=0;i<=Guide;i++)
            {
                if(i==QuickTools)links.Children.Add(Gap(Text(T("TOOLS","工具"),11,Pale,true),27,16,0,8));
                int id=i;
                string name=T(enNames[i],zhNames[i]);
                bool active=page==i;
                string ink=active?Pine:"#E1F0E9";
                var content=Row(Glyph(glyphs[i],17,active?Teal:Pale),Gap(Text(name,15,ink,active),14));
                var b=ButtonOf(content,delegate {ShowPage(id);},active?Mint:Pine);
                if(Glass.Enabled){b.Background=active?Glass.Selected:Glass.Clear;b.BorderBrush=active?C("#AAFFFFFF"):Brushes.Transparent;}
                b.HorizontalContentAlignment=HorizontalAlignment.Left;
                b.Height=39;
                AutomationProperties.SetName(b,name);
                links.Children.Add(Gap(b,13,0,13,4));
            }
            nav.Children.Add(new ScrollViewer {Content=links,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled,Focusable=false});
            return nav;
        }

        void ShowPage(int next,bool stay=false)
        {
            StopRecording();
            double offset=(stay && scroll!=null)?scroll.VerticalOffset:0;
            if(page==Practice && next!=page)DisposePractice();
            page=next;
            bool glass=(options&(1u<<22))==0;
            if(glass!=Glass.Enabled)Glass.Apply(this,Root,glass);
            Title=Product+T("  |  Settings","  |  設定");
            Root.Children.Clear();
            string name=T(enNames[page],zhNames[page]);
            var heading=Text(name,30,Ink,true);
            var header=new StackPanel();
            status=Text(T("Saved","已儲存"),13,Teal,true);
            if(page<Practice)
                header.Children.Add(Pair(heading,Row(Gap(Glyph("\uE73E",14),0,0,6),status)));
            else header.Children.Add(heading);
            header.Children.Add(Gap(Text(T(enSub[page],zhSub[page]),14,Glass.Enabled?"#334E48":Muted),0,6));
            var content=new DockPanel();
            Gap(header,34,25,34,5);
            DockPanel.SetDock(header,Dock.Top);
            content.Children.Add(header);
            body=Gap(new StackPanel(),34,0,30,26);
            scroll=new ScrollViewer {Content=body,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,Focusable=false,
                HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled};
            content.Children.Add(scroll);
            Root.Children.Add(Pair(Sidebar(),content,false));
            switch(page)
            {
                case Typing:TypingPage();break;
                case Chinese:ChinesePage();break;
                case English:EnglishPage();break;
                case Appearance:AppearancePage();break;
                case Compatibility:CompatibilityPage();break;
                case Shortcuts:ShortcutsPage();break;
                case QuickTools:ToolsPage();break;
                case Practice:PracticePage();break;
                case Guide:GuidePage();break;
            }
            if(offset>0)scroll.ScrollToVerticalOffset(offset);
        }
        void Group(string title,params FrameworkElement[] rows)
        {
            if(title!=null)body.Children.Add(Gap(Text(title,13,Muted,true),2,19,0,8));
            var items=new StackPanel();
            foreach(var r in rows)
            {
                if(r==null)continue;
                if(items.Children.Count>0)items.Children.Add(Rule(18,18));
                items.Children.Add(Gap(r,18,13,18,13));
            }
            body.Children.Add(Gap(Box(items,White,13,Line),0,title==null?15:0));
        }
        static Grid Item(string name,string description,FrameworkElement right)
        {
            var p=Stack(Text(name,15,Ink,true),description==null?null:Gap(Text(description,13,Muted),0,4));
            p.VerticalAlignment=VerticalAlignment.Center;
            right.VerticalAlignment=VerticalAlignment.Center;
            return Pair(Gap(p,0,0,16),right);
        }
        FrameworkElement Option(int bit,bool inverted,string name,string label,bool enabled=true)
        {
            uint mask=1u<<bit;
            bool selected=((options&mask)!=0)^inverted;
            var toggle=Toggle(selected,name,delegate(bool on){Change(mask,(on^inverted)?mask:0);});
            toggle.IsEnabled=enabled;
            var row=Item(name,label,toggle);
            if(!enabled)row.Opacity=.58;
            return row;
        }
        Border Segments(string[] names,int current,Action<int> choose,string[] colors=null)
        {
            var cells=new UniformGrid {Columns=names.Length};
            for(int n=0;n<names.Length;n++)
            {
                int j=n;
                bool selected=current==n;
                string active=colors==null?Teal:colors[n];
                var b=ButtonOf(names[n],delegate {choose(j);},selected?active:"#EEF3F1",selected?White:Muted,null,13);
                b.Padding=new Thickness(12,4,12,5);
                b.MinHeight=32;
                AutomationProperties.SetHelpText(b,selected?T("Selected","已選取"):"");
                cells.Children.Add(b);
            }
            var outer=Box(cells,"#EEF3F1",10);
            outer.Padding=new Thickness(3);
            return outer;
        }
        void Note(string message,string symbol="\uE946")
        {
            var glyph=Glyph(symbol,15,Teal);
            glyph.VerticalAlignment=VerticalAlignment.Top;
            body.Children.Add(Gap(Pair(Gap(glyph,1,3,10),Text(message,13,Muted),false),3,16,2));
        }

        void TypingPage()
        {
            Group(T("Language","語言"),
                Item(T("Current mode","目前模式"),T("Flow remembers your last choice across apps.","切換程式或文字欄後，沿用上次選擇的模式。"),
                    Segments(new[]{T("中  Chinese","中  中文"),T("EN  English","EN  英文")},(int)(mode&1),
                        i=>Change(1,(uint)i,true),new[]{Teal,Blue})),
                Item(T("Switch languages","切換中英"),
                    bindings[LanguageKey]==16?T("Tap Shift to keep typed letters and switch. Hold for capitals.","輕按 Shift 保留已輸入的英文字母並切換。按住可打大寫字母。"):
                        T("Edit or clear the shortcut in Shortcuts.","前往「快捷鍵」修改或清除按鍵。"),
                    ButtonOf(BindingText(LanguageKey)+"   →",delegate {ShowPage(Shortcuts);},Tint)),
                Option(14,true,T("Show the mode when switching","切換時顯示模式"),
                    T("See 中, 简 or EN next to the cursor as soon as you switch.","切換時，游標旁會即時顯示 中、简 或 EN。")));
            var methods=Segments(new[]{T("Cangjie 3","倉頡三代"),T("Cangjie 5","倉頡五代"),T("Quick 速成","速成"),T("EN → 中文","英譯中文")},(int)(options&3),i=>Change(3,(uint)i));
            Group(T("Chinese input","中文輸入"),
                Stack(Text(T("Input method","輸入法"),15,Ink,true),Gap(methods,0,10)),
                Item(T("Character set","輸出字體"),BindingText(ScriptKey),
                    Segments(new[]{T("繁  Traditional","繁體中文"),T("简  Simplified","简体中文")},(int)(mode>>1),i=>Change(2,(uint)i<<1,true))));
            var example=Row(Badge("中"),Gap(Glyph("\uE8AB",15,Muted),8,0,8),Badge("EN",Blue));
            var tryIt=ButtonOf(T("Try typing  →","開始試打  →"),delegate {ShowPage(Practice);},White,Teal,"#B4D8C9");
            var line=Pair(Pair(Gap(example,0,0,15),Text(T("Test switching and suggestions","測試模式切換及候選字"),14,Teal,true),false),tryIt);
            var panel=Box(line,Tint);
            panel.Padding=new Thickness(17,12,15,12);
            body.Children.Add(Gap(panel,0,18));
            Note(T("Settings save automatically. Return to a text field to use them.","設定會自動儲存。返回輸入欄即可使用。"));
        }

        void ChinesePage()
        {
            bool translation=(options&3)==3;
            bool cangjie=(options&3)<2;
            bool follow=(options&(1u<<3))==0;
            Group(T("Suggestions","候選字"),
                Option(2,true,T("Predict incomplete Cangjie codes","預測倉頡碼"),
                    T("Type on to see 你 with the missing radical ～火.","輸入 on，候選字會顯示「你 ～火」，提示餘下的字根。"),cangjie),
                Option(23,true,T("Allow one wrong Cangjie key","倉頡一鍵容錯"),
                    T("For 3–5 keys, onr can suggest 你 ≈ ONF. Pick a fix by number or click.","輸入 3 至 5 碼時，打錯一碼也可找到「你 ≈ ONF」。用數字鍵或滑鼠選取。"),cangjie),
                Option(4,true,T("English to Chinese suggestions","英譯中文建議"),
                    T("Type apple for 蘋果. Use a backtick first for translation only.","輸入 apple 可選「蘋果」。先按反引號可只看翻譯。"),!translation),
                Option(15,false,T("Include uncommon characters","顯示罕用字"),
                    T("Include characters from extended Unicode ranges.","加入 Unicode 擴展區漢字。"),!translation));
            Group(T("Next words","聯想字"),
                Option(3,true,T("Suggest the next character or phrase","預測下一個字或詞組"),
                    T("After 你, choose 好 and then 嗎. Use PgDn for more suggestions.","輸入「你」後可選「好」再選「嗎」。按 PgDn 查看更多聯想字。")),
                Option(24,true,T("Hong Kong conversation","香港口語"),
                    T("Prioritise local phrases such as 我聽日 → 返工.","優先顯示常用廣東話詞組，例如「我聽日 → 返工」。"),follow),
                Option(25,true,T("Mix Chinese and English","中英夾雜"),
                    T("Choose 幫我 → check → 下 without changing mode.","不用切換模式，也可連續選取「幫我 → check → 下」。"),follow && (options&(1u<<24))==0));
            Group(T("Chinese output","中文輸出"),
                Option(16,false,T("Chinese punctuation","中文標點"),
                    T("Use ， 。 ？ and ！ in Chinese mode.","在中文模式使用 ， 。 ？ 和 ！ 等全形標點。")),
                Option(19,false,T("Insert Cangjie codes with text","出字時附上倉頡碼"),
                    T("For practice, insert 倉（人戈日口） instead of 倉.","練習時一併輸入字根，例如「倉（人戈日口）」。")));
            Note(T("Space never applies a fix marked ≈. Chinese choices keep your spacing.","空白鍵不會自動套用 ≈ 修正。選取中文後不會加空格。"));
        }
        void EnglishPage()
        {
            bool enabled=(options&(1u<<18))==0;
            Group(T("English input","英文輸入"),
                Option(18,true,T("Show English suggestions","顯示英文建議"),
                    T("Turn off for direct typing in English mode.","關閉後，在英文模式直接輸入，不顯示候選字。")),
                Option(7,true,T("Offer spelling corrections","提供拼字修正"),
                    T("Type simlar and choose similar.","輸入 simlar，再選取 similar。"),enabled),
                Option(6,true,T("Predict the next word","預測下一個單字"),
                    T("After good, see suggestions such as morning.","輸入 good 後顯示 morning 等建議。"),enabled),
                Option(5,true,T("Add a space after a suggestion","選字後自動加空格"),
                    T("Applies when you choose an English suggestion.","選取英文建議後加一個空格。"),enabled));
            Group(T("While typing","輸入時"),
                Item(T("Keep exactly what you typed","保留原來拼字"),T("git stays git. Your app still receives Enter.","git 保持為 git，程式仍會收到 Enter。"),KeyCap("Enter")),
                Item(T("Keep your spelling and add a space","保留原來拼字並加空格"),null,KeyCap("Space")),
                Item(T("Choose the first visible suggestion","選取本頁第一個建議"),null,KeyCap(BindingText(FirstKey))));
            Note(T("Flow keeps the current phrase in memory for suggestions. Leaving the field clears it.","只在輸入期間保留目前詞組以提供聯想，離開輸入欄後即清除。"));
        }
        void AppearancePage()
        {
            bool hints=(options&(1u<<9))==0,letters=(options&(1u<<8))!=0;
            uint theme=(options>>10)&3,size=(options>>12)&3;
            bool dark=theme==2 || (theme==0 && Object.Equals(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","AppsUseLightTheme",1),0));
            Group(T("Candidate window","候選視窗"),
                Option(22,true,T("Frosted glass","磨砂玻璃"),
                    T("Use translucent panels and soft highlights.","使用半透明面板與柔和的高光效果。")),
                Item(T("Theme","主題"),null,Segments(new[]{T("System","跟隨系統"),T("Light","淺色"),T("Dark","深色")},(int)theme,i=>Change(3072,(uint)i<<10))),
                Item(T("Size","大小"),null,Segments(new[]{T("Small","小"),T("Regular","標準"),T("Large","大")},size==1?0:size==0?1:2,
                    i=>Change(12288,(uint)(i==0?1:i==1?0:2)<<12))),
                Option(9,true,T("Show Cangjie hints","顯示倉頡字根"),
                    T("See the missing radicals beside a prediction.","在預測字旁顯示餘下的字根。")),
                Option(8,false,T("Show letter keys with radicals","字根旁顯示英文字母"),
                    T("Show both 人弓火 and ONF.","同時顯示「人弓火」和 ONF。"),hints || (options&(1u<<19))!=0));
            body.Children.Add(Gap(Text(T("Preview","預覽"),13,Muted,true),2,20,0,8));
            string ink=dark?"#F5F8F7":Ink;
            string sub=dark?"#B4C6BE":Muted;
            string high=dark?"#6CE2BF":Teal;
            double scale=size==1?.87:size==2?1.19:1;
            var previewRows=new StackPanel();
            previewRows.Children.Add(Gap(Row(Badge((mode&2)==0?"中":"简",dark?high:Teal,dark?Pine:White),
                Gap(Text("人弓    on",16,ink,true),11)),5,2,0,7));
            string[] han={"乞","亿","你"};
            string[] codes={"","",letters?"～火  F":"～火"};
            for(int i=0;i<3;i++)
            {
                var r=Pair(Row(Gap(Text((i+1).ToString(),13,sub),11,0,18),Text(han[i],18,i==0?high:ink,true)),
                    Gap(Text(hints?codes[i]:"",13,sub),0,0,11));
                r.Height=35;
                previewRows.Children.Add(i==0?(UIElement)Box(r,dark?"#224B40":Tint,7):r);
            }
            var sample=Box(previewRows,dark?"#18211F":White,10,dark?"#32403C":Line);
            if(Glass.Enabled)sample.Background=dark?Glass.Linear("#22453E","#192A34","#1D3747",45):Glass.Linear("#DCF8EC","#F7FFFD","#D7F5ED",30);
            sample.Width=332;
            sample.Padding=new Thickness(7);
            sample.LayoutTransform=new ScaleTransform(scale,scale);
            sample.HorizontalAlignment=HorizontalAlignment.Left;
            body.Children.Add(sample);
        }

        void CompatibilityPage()
        {
            int current=(int)((options>>20)&3);
            var choice=Segments(new[]{T("Automatic","自動"),T("In the text field","文字欄內"),T("Candidate window","候選視窗")},
                current,i=>Change(3u<<20,(uint)i<<20));
            string description=current==1?
                T("Show unfinished text in the app. If the field rejects it, pass the keys to the app.","直接在程式內顯示倉頡碼。若文字欄拒絕組字，按鍵會直接交回程式。"):
                current==2?
                T("In supported desktop apps, keep unfinished codes in the candidate window and insert only the chosen text.","在支援的桌面程式中，倉頡碼只在候選視窗顯示，選字後才輸入文字。"):
                T("Use the candidate window in League of Legends and when an editor rejects inline composition. Other apps keep normal typing.","在《英雄聯盟》遊戲內及無法顯示組字的編輯器中，自動改用候選視窗。其他程式維持一般輸入。");
            Group(T("Composition","組字方式"),Stack(choice,Gap(Text(description,14,Muted),2,12,2,2)));
            var banner=Box(Stack(
                Row(Gap(Glyph("\uE7FC",21,Teal),0,0,10),Text("League of Legends",17,Teal,true)),
                Gap(Text(T("Open game chat and select Cangjie Flow with Win + Space. Tap Shift for 中, then type onf and press Space for 你.",
                    "打開遊戲聊天欄，按 Win + Space 選擇 Cangjie Flow。按 Shift 切換至「中」，輸入 onf 再按空白鍵即可打出「你」。"),14,Ink),0,11),
                Gap(Text(T("The game must accept Windows text services. This setting cannot enable a blocked keyboard or change Vanguard.",
                    "遊戲必須支援 Windows 文字服務。此設定無法啟用被封鎖的輸入法，亦不會更改 Vanguard。"),13,Muted),0,10)),Tint);
            banner.Padding=new Thickness(18,16,18,17);
            body.Children.Add(Gap(banner,0,17));
            Group(T("In candidate window mode","使用候選視窗時"),
                Item(T("Chinese","中文"),T("Choose the character before leaving the field.","離開文字欄前先完成選字。"),KeyCap("Space")),
                Item(T("English","英文"),T("English keys go straight to the app, without suggestions.","英文字母直接輸入程式，不顯示建議。"),Badge("EN",Blue)));
            Note(T("Only the current app's name is checked. Flow uses Windows text services and never changes game files.",
                "只會比對目前程式的名稱。Flow 使用 Windows 文字服務，不會更改遊戲檔案。"));
        }

        void GuidePage()
        {
            Group(T("Getting started","開始使用"),
                Item(T("Choose your keyboard","選擇輸入法"),
                    installed?T("Select Cangjie Flow · 倉頡 in the Windows list.","在 Windows 清單選擇 Cangjie Flow · 倉頡。"):
                              T("Run CangjieFlow-Setup.exe first. You can try typing here now.","請先執行 CangjieFlow-Setup.exe。你亦可以先在試打區練習。"),
                    KeyCap("Win + Space")),
                Item(T("Switch between Chinese and English","切換中文及英文"),null,KeyCap(BindingText(LanguageKey))),
                Item(T("Switch between 繁體 and 简体","切換繁體及簡體"),null,KeyCap(BindingText(ScriptKey))),
                Item(T("Choose the first visible suggestion","選取本頁第一個建議"),null,KeyCap(BindingText(FirstKey))),
                Item(T("Choose a suggestion","選取建議"),T("You can also click a row.","也可用滑鼠點選。"),KeyCap("1 – 8")),
                Item(T("Change the suggestion page","候選字翻頁"),null,KeyCap("PgUp / PgDn")),
                Item(T("Cancel or hide suggestions","取消輸入或關閉候選字"),null,KeyCap("Esc")),
                Item(T("Open quick tools","開啟快選工具"),T("Clipboard, phrases, emoji, symbols and dates.","剪貼簿、常用語、表情符號、常用符號和日期。"),KeyCap(BindingText(MenuKey))),
                Item(T("Open Flow clipboard","開啟快選剪貼簿"),null,KeyCap(BindingText(ClipboardKey))),
                Item(T("Open Windows clipboard history","開啟 Windows 剪貼簿記錄"),null,KeyCap("Win + V")));
            Group(T("About Cangjie Flow","關於 Cangjie Flow"),
                Item(T("Offline keyboard","離線鍵盤"),T("Only your settings, mode and saved phrases are stored locally.","內置離線字典，只在本機儲存偏好設定、語言模式及自訂常用語。"),
                    ButtonOf(T("Try typing","前往試打"),delegate{ShowPage(Practice);},Tint)),
                Item(T("Restore defaults","還原預設設定"),T("Reset this keyboard to Cangjie 3 and Traditional Chinese.","將此輸入法重設為倉頡三代和繁體中文。"),
                    ButtonOf(T("Reset…","重設…"),Reset,White,Teal,Line)));
            Note(T("For removal, open Windows Settings → Apps → Installed apps → Cangjie Flow. Your other keyboards are separate.",
                "如要移除，請前往 Windows 設定 → 應用程式 → 已安裝的應用程式 → Cangjie Flow。其他鍵盤不受影響。"));
        }
        void Reset()
        {
            if(preview || MessageBox.Show(this,T("Reset typing, shortcuts and appearance? Your phrases will be kept.","重設輸入、快捷鍵及外觀設定？自訂常用語會保留。"),Product,
                MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)!=MessageBoxResult.Yes)return;
            mode=options=0;
            StoreBindings(DefaultBindings());
            Save("Options",0); Save("Mode",0);
            ShowPage(Typing);
        }

        [STAThread]
        static int Main(string[] args)
        {
            bool test=args.Length>0&&(args[0]=="--render"||args[0]=="--selftest");
            try
            {
                SafeDllSearch();
                var app=new Application();
                var win=new Settings(test,args.Length>0 && args[0]=="--practice"?Practice:args.Length>0 && args[0]=="--tools"?QuickTools:Typing);
                if(test)
                {
                    win.SelfTest();
                    if(args[0]=="--render" && args.Length==2)
                    {
                        win.installed=true;
                        foreach(bool tc in new[]{false,true})
                        {
                            win.zh=tc;
                            for(int i=0;i<=Guide;i++)
                            {
                                win.ShowPage(i);
                                if(i==Practice)win.Example(0);
                                win.Render(Path.Combine(args[1],(tc?"zh":"en")+i+".png"),968,694);
                            }
                            win.ShowPage(Typing);
                            win.Render(Path.Combine(args[1],(tc?"zh":"en")+"Small.png"),805,492);
                        }
                    }
                    win.DisposePractice();
                    Console.WriteLine("Settings test passed. No preferences were changed.");
                    return 0;
                }
                return app.Run(win);
            }
            catch(Exception ex)
            {
                if(test)Console.Error.WriteLine(ex.ToString());
                else MessageBox.Show(ex.Message,Product,MessageBoxButton.OK,MessageBoxImage.Error);
                return 1;
            }
        }
    }
}

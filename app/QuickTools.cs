using System;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using Microsoft.Win32;

namespace CangjieFlow
{
    internal sealed partial class Settings
    {
        string savedPhrases, draftPhrases;
        TextBox phraseBox;
        Button savePhrases;
        TextBlock phraseCount;

        string NormalizePhrases(string rawText, out int count, out string error)
        {
            var entries = new List<string>();
            error = null;
            foreach (string row in rawText.Split(new[]{'\n'}))
            {
                string line = row.Trim();
                if (line.Length==0 || entries.Contains(line)) continue;
                if (line.Length>120 || Array.Exists(line.ToCharArray(),Char.IsControl))
                {
                    error=T("Use up to 120 characters per line and remove tabs.",
                            "每行最多 120 個字元，請移除定位字元。");
                    break;
                }
                entries.Add(line);
                if(entries.Count>48)
                {
                    error=T("Keep up to 48 different phrases.","最多可儲存 48 句不同的常用語。");
                    break;
                }
            }
            count = entries.Count;
            return String.Join("\r\n",entries.ToArray());
        }

        void PhraseStatus()
        {
            int count;
            string error;
            string normalized=NormalizePhrases(draftPhrases,out count,out error);
            bool dirty=normalized!=savedPhrases || error!=null;
            phraseCount.Text=error??(count+" / 48    "+(dirty?T("Unsaved changes","尚未儲存"):T("Saved","已儲存")));
            phraseCount.Foreground=C(error!=null?"#AD3521":dirty?Muted:Teal);
            savePhrases.IsEnabled=dirty && error==null;
            status.Text=error!=null?T("Check phrases","請檢查常用語"):dirty?T("Unsaved phrases","常用語尚未儲存"):T("Saved","已儲存");
        }

        void StorePhrases()
        {
            int count;
            string error;
            string normalized=NormalizePhrases(draftPhrases,out count,out error);
            if(error!=null){PhraseStatus();return;}
            try
            {
                if(!preview)
                {
                    using(var key=Registry.CurrentUser.CreateSubKey(KeyPath))
                    {
                        if(normalized.Length==0)key.DeleteValue("QuickPhrases",false);
                        else key.SetValue("QuickPhrases",normalized,RegistryValueKind.String);
                    }
                }
                draftPhrases=savedPhrases=normalized;
                phraseBox.Text=normalized;
                PhraseStatus();
            }
            catch(Exception ex)
            {
                MessageBox.Show(this,T("Unable to save phrases. ","未能儲存常用語。")+ex.Message,Product,MessageBoxButton.OK,MessageBoxImage.Error);
            }
        }

        void ToolsPage()
        {
            bool tools=(options&(1u<<26))==0;
            bool clipboard=(options&(1u<<27))==0;
            var shortcuts=new UniformGrid {Columns=5};
            string[] labels=zh?new[]{"剪貼簿","常用語","表情符號","常用符號","日期時間"}:
                                new[]{"Clipboard","Phrases","Emoji","Symbols","Date & time"};
            string[] icons={"\uE77F","\uE8BD","\uE899","\uE8D2","\uE787"};
            for(int i=0;i<labels.Length;i++)
            {
                int number=i+1;
                var label=Row(Text(number.ToString(),12,Muted,true),Gap(Text(labels[i],13,Teal,true),6));
                label.HorizontalAlignment=HorizontalAlignment.Center;
                var icon=Glyph(icons[i],19,Teal);
                icon.HorizontalAlignment=HorizontalAlignment.Center;
                var button=ButtonOf(Stack(icon,Gap(label,0,6)),delegate{PreviewTool(number);},Tint);
                button.Padding=new Thickness(3,10,3,9);
                button.IsEnabled=tools && (i!=0 || clipboard);
                button.ToolTip=BindingText(number)+"   ·   "+T("Try in the practice area","在試打區體驗");
                AutomationProperties.SetName(button,labels[i]+" "+T("preview","預覽"));
                shortcuts.Children.Add(Gap(button,i==0?0:4,0,i==4?0:4));
            }
            body.Children.Add(Gap(shortcuts,0,14));
            Group(null,
                Option(26,true,T("Quick tools menu","快選選單"),
                    (bindings[MenuKey]!=0?BindingText(MenuKey)+"   →   1–5     ":"")+
                    T("Click a tile above to practise.","點選上方按鈕可在試打區體驗。")),
                Option(27,true,T("Clipboard picker","剪貼簿快選"),
                    (bindings[ClipboardKey]!=0?BindingText(ClipboardKey)+"   ·   ":"")+
                    T("Reads Windows text on demand. Flow keeps no copies.",
                      "只在開啟時讀取 Windows 剪貼簿文字。Flow 不會儲存副本。"),tools));

            if(savedPhrases==null)
            {
                string text=preview?"":(Registry.GetValue(@"HKEY_CURRENT_USER\"+KeyPath,"QuickPhrases","") as string)??"";
                draftPhrases=savedPhrases=text;
            }
            phraseBox=new TextBox {Text=draftPhrases,AcceptsReturn=true,AcceptsTab=false,Padding=new Thickness(10,5,8,5),
                FontSize=15,Foreground=C(Ink),Background=Brushes.Transparent,BorderThickness=new Thickness(0),
                TextWrapping=TextWrapping.NoWrap,Height=98,
                VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Auto};
            // Practice captures virtual keys. The phrase editor is a normal Windows text field.
            InputMethod.SetIsInputMethodEnabled(phraseBox,true);
            AutomationProperties.SetName(phraseBox,T("My phrases, one per line","我的常用語，每行一句"));
            var outline=Box(phraseBox,"#F8FCFA",8,"#BCD9CE");
            phraseBox.GotKeyboardFocus+=delegate{outline.BorderBrush=C(Teal);};
            phraseBox.LostKeyboardFocus+=delegate{outline.BorderBrush=C("#BCD9CE");};
            savePhrases=ButtonOf(T("Save phrases","儲存常用語"),StorePhrases,Teal,White);
            phraseCount=Text("",13,Muted);
            var title=Text(T("My phrases","我的常用語"),16,Ink,true);
            var detail=Text(T("One phrase per line. Your phrases appear first in both languages.",
                              "每行一句。自訂常用語會排在中英文清單最前面。"),13,Muted);
            var summary=Pair(Gap(phraseCount,0,0,8),savePhrases);
            Group(null,Stack(title,Gap(detail,0,4,0,10),outline,Gap(summary,0,10)));
            phraseBox.TextChanged+=delegate{draftPhrases=phraseBox.Text;PhraseStatus();};
            phraseBox.PreviewKeyDown+=delegate(object sender,KeyEventArgs args){
                if(args.Key==Key.S && Keyboard.Modifiers==ModifierKeys.Control){
                    StorePhrases();
                    args.Handled=true;
                }
            };
            PhraseStatus();
            Note(T("Phrases are stored as plain text in your Windows profile. Avoid saving passwords or codes here.",
                   "常用語以純文字儲存在你的 Windows 帳戶內。請勿儲存密碼或驗證碼。"));
            Note(T("Type a keyword to find emoji. Use ← and → for groups, . for skin tone, and Esc to return to typing.",
                   "輸入英文關鍵字搜尋表情符號。用 ← → 切換分類，按 . 選擇膚色，按 Esc 返回輸入。"));
        }

        void PreviewTool(int number)
        {
            ShowPage(Practice);
            BeginPractice(options,mode);
            Dispatch(517,(uint)number);
            PaintTrial();
            field.Focus();
        }
    }
}

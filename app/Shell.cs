using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Runtime.InteropServices;

[assembly: AssemblyCompany("Cangjie Flow")]
[assembly: AssemblyProduct("Cangjie Flow · 倉頡")]
[assembly: AssemblyVersion("0.1.0.0")]
[assembly: AssemblyFileVersion("0.1.0.0")]

namespace CangjieFlow
{
    // Shared visual primitives for the settings window and the installer.
    internal abstract class Shell : Window
    {
        protected const string Mint="#B7F4D8", Teal="#006B54", Tint="#DFF4EA", Muted="#506761";
        protected const string Ink="#172F2A", Line="#DFE8E4", Paper="#F5F8F7", White="#FFFFFF";
        protected const string Pine="#112F2B", Pale="#A3C3B8", Blue="#295FBD";
        protected bool zh;
        protected string T(string en, string tc) { return zh ? tc : en; }
        protected readonly Grid Root = new Grid();
        static readonly Dictionary<string,SolidColorBrush> palette = new Dictionary<string,SolidColorBrush>();
        protected static SolidColorBrush C(string hex)
        {
            SolidColorBrush b;
            if(!palette.TryGetValue(hex,out b))
            {
                b=new SolidColorBrush((Color)ColorConverter.ConvertFromString(hex));
                b.Freeze();
                palette.Add(hex,b);
            }
            return b;
        }

        static BitmapFrame logo;
        protected static Image Logo(int size)
        {
            if(logo==null)
            {
                using(Stream src=Assembly.GetExecutingAssembly().GetManifestResourceStream("Flow.ico"))
                {
                    var decoder=new IconBitmapDecoder(src,BitmapCreateOptions.PreservePixelFormat,BitmapCacheOption.OnLoad);
                    logo=decoder.Frames[decoder.Frames.Count-1];
                    logo.Freeze();
                }
            }
            var icon=new Image {Source=logo,Height=size,Width=size,Stretch=Stretch.Uniform};
            RenderOptions.SetBitmapScalingMode(icon,BitmapScalingMode.HighQuality);
            return icon;
        }

        protected Shell()
        {
            Title="Cangjie Flow · 倉頡";
            Icon=Logo(32).Source;
            Background=C(Paper);
            Foreground=C(Ink);
            Root.Background=Glass.Initial;
            SourceInitialized+=delegate{Glass.Apply(this,Root,Glass.Enabled);};
            Content=Root;
            FontFamily=new FontFamily("Segoe UI, Microsoft JhengHei UI");
            FontSize=14;
            WindowStartupLocation=WindowStartupLocation.CenterScreen;
            UseLayoutRounding=true;
            SnapsToDevicePixels=true;
            TextOptions.SetTextFormattingMode(this, TextFormattingMode.Display);
            InputMethod.SetIsInputMethodEnabled(this,false);
        }
        protected static TextBlock Text(string s,double size=14,string color=Ink,bool strong=false)
        {
            return new TextBlock { Text=s,FontSize=size,Foreground=C(color),
                FontWeight=strong?FontWeights.SemiBold:FontWeights.Normal,
                TextWrapping=TextWrapping.Wrap,VerticalAlignment=VerticalAlignment.Center };
        }
        protected static TextBlock Glyph(string s,double size=16,string color=Teal)
        {
            var t=Text(s,size,color);
            t.FontFamily=new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets");
            t.TextWrapping=TextWrapping.NoWrap;
            return t;
        }
        protected static Border Box(UIElement child,string fill=White,double radius=12,string stroke=null)
        {
            bool frosted=Glass.Enabled && fill==White && stroke==Line && radius>=10;
            Brush surface=C(fill);
            if(frosted)surface=Glass.Card;
            else if(Glass.Enabled && fill==Pine)surface=Glass.Side;
            else if(Glass.Enabled && radius>=11 && fill==Tint)surface=Glass.Band;
            else if(Glass.Enabled && fill==Paper && radius==0)surface=Glass.Light;
            return new Border {Child=child,Background=surface,CornerRadius=new CornerRadius(frosted?16:radius),
                BorderBrush=frosted?Glass.Edge:stroke==null?null:C(stroke),BorderThickness=new Thickness(stroke==null?0:1)};
        }
        protected static StackPanel Stack(params UIElement[] children)
        {
            var p=new StackPanel();
            foreach(var child in children) if(child!=null)p.Children.Add(child);
            return p;
        }
        protected static StackPanel Row(params UIElement[] children)
        {
            var p=Stack(children);
            p.Orientation=Orientation.Horizontal;
            p.VerticalAlignment=VerticalAlignment.Center;
            return p;
        }
        protected static TElement Gap<TElement>(TElement item,double left=0,double top=0,double right=0,double bottom=0) where TElement:FrameworkElement
        {
            item.Margin=new Thickness(left,top,right,bottom);
            return item;
        }
        protected static Grid Pair(FrameworkElement left,FrameworkElement right,bool wideLeft=true)
        {
            var p=new Grid();
            var wide=new GridLength(1,GridUnitType.Star);
            p.ColumnDefinitions.Add(new ColumnDefinition {Width=wideLeft?wide:GridLength.Auto});
            p.ColumnDefinitions.Add(new ColumnDefinition {Width=wideLeft?GridLength.Auto:wide});
            Grid.SetColumn(right,1);
            p.Children.Add(left);
            p.Children.Add(right);
            return p;
        }
        protected static Border Rule(double left=0,double right=0)
        {
            return Gap(new Border {Height=1,Background=C(Line)},left,0,right);
        }
        const string TemplateOpen="<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' ";
        static readonly ControlTemplate buttonTemplate=(ControlTemplate)XamlReader.Parse(TemplateOpen+@"
          TargetType='{x:Type Button}'>
          <Border x:Name='pad' CornerRadius='8' Background='{TemplateBinding Background}'
            BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='{TemplateBinding BorderThickness}'
            Padding='{TemplateBinding Padding}'>
            <Grid>
              <ContentPresenter HorizontalAlignment='{TemplateBinding HorizontalContentAlignment}' VerticalAlignment='Center'/>
              <Border x:Name='hover' CornerRadius='8' Margin='-5,-4' Background='#14088267' Opacity='0' IsHitTestVisible='False'/>
            </Grid>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='hover' Property='Opacity' Value='1'/></Trigger>
            <Trigger Property='IsPressed' Value='True'><Setter TargetName='pad' Property='Opacity' Value='.72'/></Trigger>
            <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='pad' Property='BorderBrush' Value='#35AE87'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter TargetName='pad' Property='Opacity' Value='.48'/></Trigger>
          </ControlTemplate.Triggers></ControlTemplate>");
        static readonly ControlTemplate toggleTemplate=(ControlTemplate)XamlReader.Parse(TemplateOpen+@"
          TargetType='{x:Type ToggleButton}'>
          <Border Background='Transparent' Padding='3'>
            <Border x:Name='track' Width='42' Height='24' CornerRadius='12' BorderThickness='1' BorderBrush='#BCCDC7' Background='#D3DEDA'>
              <Ellipse x:Name='dot' Width='16' Height='16' Fill='White' Margin='3,0' HorizontalAlignment='Left'/>
            </Border>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property='IsChecked' Value='True'>
              <Setter TargetName='track' Property='Background' Value='#007B60'/>
              <Setter TargetName='track' Property='BorderBrush' Value='#007B60'/>
              <Setter TargetName='dot' Property='HorizontalAlignment' Value='Right'/>
            </Trigger>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='track' Property='BorderBrush' Value='#004638'/></Trigger>
            <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='track' Property='BorderBrush' Value='#081D46'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter TargetName='track' Property='Opacity' Value='.45'/></Trigger>
          </ControlTemplate.Triggers></ControlTemplate>");
        protected static Button ButtonOf(object label,Action click,string fill=White,string ink=Teal,string stroke=null,double size=14)
        {
            var b=new Button {Content=label,Template=buttonTemplate,Background=C(fill),Foreground=C(ink),
                BorderBrush=stroke==null?Brushes.Transparent:C(stroke),BorderThickness=new Thickness(1),
                FontSize=size,FontWeight=FontWeights.SemiBold,Cursor=Cursors.Hand,MinHeight=34,
                HorizontalContentAlignment=HorizontalAlignment.Center,VerticalContentAlignment=VerticalAlignment.Center,
                Padding=new Thickness(13,6,13,7)};
            if(label is string)AutomationProperties.SetName(b,(string)label);
            b.Click+=delegate {click();};
            return b;
        }
        protected static ToggleButton Toggle(bool initial,string name,Action<bool> changed)
        {
            var b=new ToggleButton {Template=toggleTemplate,IsChecked=initial,Cursor=Cursors.Hand,VerticalAlignment=VerticalAlignment.Center};
            AutomationProperties.SetName(b,name);
            b.Click+=delegate {changed(b.IsChecked==true);};
            return b;
        }
        protected static Border KeyCap(string key)
        {
            var t=Text(key,13,Ink,true);
            t.TextAlignment=TextAlignment.Center;
            var b=Box(t,Paper,6,"#D5E1DC");
            b.Padding=new Thickness(9,3,9,4);
            b.MinWidth=29;
            b.VerticalAlignment=VerticalAlignment.Center;
            return b;
        }
        protected static Border Badge(string name,string bg=Teal,string color=White)
        {
            var t=Text(name,15,color,true);
            t.TextAlignment=TextAlignment.Center;
            var b=Box(t,bg,8);
            b.Padding=new Thickness(9,5,9,6);
            b.MinWidth=42;
            b.VerticalAlignment=VerticalAlignment.Center;
            return b;
        }
        // Off-screen layout checks use the real controls and fonts. No desktop
        // capture, keyboard switching, installation or preferences are involved.
        protected void Render(string path,int width,int height)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path)));
            Root.Measure(new Size(width,height));
            Root.Arrange(new Rect(0,0,width,height));
            Root.UpdateLayout();
            var img=new RenderTargetBitmap(width,height,96,96,PixelFormats.Pbgra32);
            img.Render(Root);
            var encoder=new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(img));
            using(var output=File.Create(path))encoder.Save(output);
        }
        [DllImport("kernel32.dll",SetLastError=true)]
        static extern bool SetDefaultDllDirectories(uint flags);
        protected static void SafeDllSearch()
        {
            if(!SetDefaultDllDirectories(0x800 | 0x200))
                throw new System.ComponentModel.Win32Exception();
        }
    }
}

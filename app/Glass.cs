using System;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

namespace CangjieFlow
{
    // A light translucent surface over Windows Desktop Acrylic. The vector
    // artwork is local and frozen. There is no screen or wallpaper capture.
    internal static class Glass
    {
        [StructLayout(LayoutKind.Sequential)]
        struct Margins
        {
            internal int left,right,top,bottom;
        }
        [DllImport("dwmapi.dll",ExactSpelling=true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        static extern int DwmSetWindowAttribute(IntPtr window,int attribute,ref int value,int bytes);
        [DllImport("dwmapi.dll",ExactSpelling=true)]
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        static extern int DwmExtendFrameIntoClientArea(IntPtr window,ref Margins frame);
        static Color ColorOf(string s) {return (Color)ColorConverter.ConvertFromString(s);}
        static bool Allowed()
        {
            if(SystemParameters.HighContrast)return false;
            return !Object.Equals(0,Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","EnableTransparency",1));
        }

        internal static LinearGradientBrush Linear(string a,string b,string c,double degrees)
        {
            var brush=new LinearGradientBrush(ColorOf(a),ColorOf(c),degrees);
            brush.GradientStops.Add(new GradientStop(ColorOf(b),.5));
            brush.Freeze();
            return brush;
        }
        static Brush Glow(string hue)
        {
            var c=ColorOf(hue);
            var brush=new RadialGradientBrush(c,Color.FromArgb(0,c.R,c.G,c.B));
            brush.GradientStops.Add(new GradientStop(Color.FromArgb((byte)(c.A*0.6),c.R,c.G,c.B),.48));
            return brush;
        }
        static ImageBrush Frost()
        {
            const int side=128;
            var rnd=new Random(72);
            var px=new byte[side*side*4];
            for(int n=0;n<px.Length;n+=4)
            {
                byte t=rnd.Next(2)==1?(byte)255:(byte)0;
                px[n]=px[n+1]=px[n+2]=t;
                px[n+3]=(byte)rnd.Next(2,10);
            }
            var bitmap=BitmapSource.Create(side,side,96,96,PixelFormats.Bgra32,null,px,side*4);
            bitmap.Freeze();
            return new ImageBrush(bitmap){TileMode=TileMode.Tile,Viewport=new Rect(0,0,side,side),
                ViewportUnits=BrushMappingMode.Absolute,Stretch=Stretch.Fill};
        }
        static DrawingBrush Surface(bool acrylic)
        {
            var rect=new Rect(0,0,1000,730);
            var art=new DrawingGroup {ClipGeometry=new RectangleGeometry(rect)};
            using(var g=art.Open())
            {
                g.DrawRectangle(acrylic?Linear("#B3D4F5EE","#A3EAF2FE","#AFE2F7F0",42):
                    Linear("#CFECE5","#E5F0F7","#DDF3ED",42),null,rect);
                g.DrawEllipse(Glow("#BE65D8B7"),null,new Point(955,51),405,350);
                g.DrawEllipse(Glow("#AD97C3FB"),null,new Point(520,708),512,340);
                g.DrawEllipse(Glow("#B070E8CC"),null,new Point(230,300),322,333);
                g.DrawEllipse(Glow("#BFE2D8FD"),null,new Point(654,20),289,245);
                g.DrawEllipse(Glow("#B1BCECE5"),null,new Point(1000,450),336,338);
                g.PushTransform(new RotateTransform(-27,650,320));
                g.DrawEllipse(Linear("#35FFFFFF","#00FFFFFF","#7AE4FFF4",120),
                    new Pen(Linear("#00FFFFFF","#84FFFFFF","#25FFFFFF",5),1.4),new Point(750,640),566,281);
                g.DrawEllipse(Linear("#73FFFFFF","#00FFFFFF","#4AD2FFFE",135),
                    new Pen(Linear("#06FFFFFF","#A8FFFFFF","#06FFFFFF",40),1.2),new Point(796,270),414,148);
                g.DrawEllipse(Linear("#88FFFFFF","#24FFFFFF","#3024D6B0",140),null,new Point(810,376),684,102);
                g.Pop();
                g.DrawRectangle(Frost(),null,rect);
            }
            var background=new DrawingBrush(art){Stretch=Stretch.Fill};
            background.Freeze();
            return background;
        }
        internal static readonly Brush Card=Linear("#E4FFFFFF","#B9FFFFFF","#D4FCFFFE",112);
        internal static readonly Brush Edge=Linear("#FFFFFFFF","#8EFFFFFF","#B59FC8C5",72);
        internal static readonly Brush Side=Linear("#EE0A3232","#E5133734","#EB173644",104);
        internal static readonly Brush Selected=Linear("#F2DDFFF5","#D3AEF3DD","#E089E3CD",42);
        internal static readonly Brush Band=Linear("#CCF4FFFA","#ADDBFAED","#C8DCFFF4",105);
        internal static readonly Brush Light=Linear("#AAF8FEFF","#92FFFFFF","#AFF5FFFE",130);
        internal static readonly Brush Clear=new SolidColorBrush(Colors.Transparent);
        static readonly Brush Fallback=Surface(false),Desktop=Surface(true);
        internal static bool Enabled=Allowed();
        internal static Brush Initial {get{return Enabled?Fallback:Brushes.WhiteSmoke;}}
        internal static void Apply(Window win,FrameworkElement root,bool enable)
        {
            Enabled=enable && Allowed();
            var panel=(System.Windows.Controls.Panel)root;
            panel.Background=Initial;
            var h=new WindowInteropHelper(win).Handle;
            if(h==IntPtr.Zero)return;
            var source=HwndSource.FromHwnd(h);
            if(source==null || source.CompositionTarget==null)return;
            try
            {
                const int backdrop=38, desktopAcrylic=3, none=1;
                int value=Enabled?desktopAcrylic:none;
                int edge=Enabled?-1:0;
                var frame=new Margins {left=edge,right=edge,top=edge,bottom=edge};
                if(DwmSetWindowAttribute(h,backdrop,ref value,4)==0 &&
                    DwmExtendFrameIntoClientArea(h,ref frame)==0)
                {
                    win.Background=Enabled?Brushes.Transparent:Brushes.WhiteSmoke;
                    source.CompositionTarget.BackgroundColor=Enabled?Colors.Transparent:Colors.WhiteSmoke;
                    panel.Background=Enabled?Desktop:Initial;
                }
            }
            catch(DllNotFoundException) {}
            catch(EntryPointNotFoundException) {}
        }
    }
}

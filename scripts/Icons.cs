using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.IO;
using System.Collections.Generic;

class MakeIcons {
  static void Draw(Graphics g,int size,string mode) {
    g.SmoothingMode=SmoothingMode.AntiAlias;
    g.TextRenderingHint=TextRenderingHint.AntiAliasGridFit;
    g.ScaleTransform(size/128f,size/128f);
    var rect=new GraphicsPath();
    int radius=mode==""?52:34;
    rect.AddArc(1,1,radius,radius,180,90);
    rect.AddArc(127-radius,1,radius,radius,270,90);
    rect.AddArc(127-radius,127-radius,radius,radius,0,90);
    rect.AddArc(1,127-radius,radius,radius,90,90);
    rect.CloseFigure();
    using(var bg=new LinearGradientBrush(new PointF(0,0),new PointF(115,128),
        mode=="EN"?Color.FromArgb(48,101,196):Color.FromArgb(12,139,111),
        mode=="EN"?Color.FromArgb(29,55,130):Color.FromArgb(1,78,71)))g.FillPath(bg,rect);
    if(mode=="") {
      using(var ink=new Pen(Color.White,12f)){
        ink.StartCap=ink.EndCap=LineCap.Round;ink.LineJoin=LineJoin.Round;
        g.DrawLines(ink,new[]{new PointF(25,55),new PointF(64,25),new PointF(103,55)});
        g.DrawLines(ink,new[]{new PointF(88,62),new PointF(43,62),new PointF(43,96),new PointF(60,96)});
      }
      using(var dot=new SolidBrush(Color.FromArgb(167,244,198)))g.FillEllipse(dot,75,82,24,24);
    } else {
      using(var f=new Font(mode=="EN"?"Segoe UI":"Microsoft JhengHei UI",mode=="EN"?67:101,FontStyle.Bold,GraphicsUnit.Pixel)){
        using(var fmt=new StringFormat(StringFormat.GenericTypographic)) {
          fmt.Alignment=StringAlignment.Center;fmt.LineAlignment=StringAlignment.Center;
          g.DrawString(mode,f,Brushes.White,new RectangleF(-10,mode=="EN"?-2:2,148,128),fmt);
        }
      }
    }
  }
  static void Icon(string file,string mode) {
    int[] sizes={16,20,24,32,40,48,64,96,128,256};
    using(var stream=File.Create(file))
    using(var w=new BinaryWriter(stream)){
      w.Write((short)0);w.Write((short)1);w.Write((short)sizes.Length);
      int offset=6+16*sizes.Length;
      var images=new List<byte[]>();
      foreach(int n in sizes){
        using(var b=new Bitmap(n,n,PixelFormat.Format32bppArgb))
        using(var g=Graphics.FromImage(b))
        using(var m=new MemoryStream()){
          Draw(g,n,mode);
          b.Save(m,ImageFormat.Png);byte[] bytes=m.ToArray();images.Add(bytes);
          w.Write((byte)n);w.Write((byte)n);w.Write((short)0);
          w.Write((short)1);w.Write((short)32);w.Write(bytes.Length);w.Write(offset);
          offset+=bytes.Length;
        }
      }
      foreach(var data in images)w.Write(data);
    }
  }
  static void Main(){
    Icon("app/Flow.ico","");Icon("app/Traditional.ico","中");Icon("app/English.ico","EN");Icon("app/Simplified.ico","简");
  }
}

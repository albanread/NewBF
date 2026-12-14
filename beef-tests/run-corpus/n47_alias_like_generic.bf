// expect: 42
// N47: an alias with the name of the generic type it stands for, and `.Case` as a default.
using System;
using System.Threading;
namespace Geo
{
	public struct Rect<T> where T : operator T + T
	{
		public T x, w;
		public this(T a, T b) { x = a; w = b; }
		public Self Inter(Self o) => .(Math.Max(x, o.x), Math.Min(w, o.w));
	}
	typealias Rect = Rect<float>;
}
namespace Gfx
{
	using Geo;
	class Base {
		public enum Flags { A = 1, Tip = 0x8000'0000, Log = 0x1'0000'0000 }
		public Flags mF = .Tip;
		public enum ShowKind { Hide, Normal }
	}
	class Win : Base {
		public enum ShowKind { case Hide; case Normal; public bool Vis => this == .Normal; }
		public int mN;
		public virtual void Resize(int x, ShowKind k = .Normal) { mN += k == .Normal ? x : 100; }
	}
	class G {
		public Rect?[] mStack = new Rect?[4] ~ delete _;
		public Rect? mClip = null;
		public int Run()
		{
			Rect m = .(1, 2);
			if (!mClip.HasValue) mStack[0] = Rect(1, 5);
			mClip = mStack[0];
			mStack[1] = mClip.Value.Inter(Rect(3, 4));
			Rect c = mClip.GetValueOrDefault();
			mStack[0] = null;
			mClip = null;
			return (int)(mStack[1].Value.x + mStack[1].Value.w + c.w) + (mClip.HasValue ? 100 : 0); // 3 + 4 + 5
		}
	}
}
namespace App
{
	using Gfx;
	class Image { public int n; public this(int i) { n = i; } }
	class Theme { public enum Idx { A, B, COUNT } public static Theme sT ~ delete _; public Image[] mImages = new Image[(int32)Enum.GetCount<Idx>()] ~ { for (var i in _) delete i; delete _; }; }
	class Program
	{
		static int Draw(bool over)
		{
			Image im = over ? Theme.sT.mImages[(int32)Theme.Idx.A] : Theme.sT.mImages[(int32)Theme.Idx.B];
			return im.n;
		}
		public static int32 Main()
		{
			Interlocked.Fence();
			Theme.sT = new Theme();
			for (int i < 3) Theme.sT.mImages[i] = new Image(i + 1);
			Win w = scope Win();
			w.Resize(7);
			int r = scope G().Run() + Draw(true) + Draw(false) * 10 + w.mN; // 12 + 1 + 20 + 7
			if (w.mF.HasFlag(.Tip)) r += 2;
			return (int32)r;
		}
	}
}

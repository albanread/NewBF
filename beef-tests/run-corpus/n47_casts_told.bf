// expect: 128
// N47: `(.)` where an index, a `case` or an overload tells the type.
using System;
using System.Collections;
delegate void Moved(int a);
class Program
{
	static Moved sMoved ~ delete _;
	static int sGot;
	static void OnMoved(int a) { sGot += a; }
	static int32 Image(int i) => (int32)i;
	class Img { public int mId; public this(int i) { mId = i; } }
	static List<Img> sImgs = new List<Img>() ~ { for (var i in _) delete i; delete _; };
	enum Idx { Active, Over }
	static void Key(char32 c)
	{
		switch (c)
		{
		case (.)'A': sGot += 100;
		case (.)'B': sGot += 1000;
		default:
		}
	}
	public static int32 Main()
	{
		List<uint8> data = scope .();
		uint8[4] buf = .(1, 2, 3, 4);
		void* p = &buf;
		data.AddRange(.((.)p, 3));
		String s = scope String("ab");
		s.Insert(s.Length, StringView((.)"cd".Ptr, 2));
		float th = 1.5f;
		int ofs = 1;
		ofs += (.)Math.Ceiling(th) + 2;
		sImgs.Add(new Img(0)); sImgs.Add(new Img(1));
		bool over = true;
		Img im = null;
		if (ofs > 0)
			im = (over || ofs == 3) ? sImgs[(int32)Program.Idx.Over] : sImgs[(int32)Program.Idx.Active];
		Dictionary<int32, int> dict = scope .();
		int16 id = 7;
		dict[(.)id] = 5;
		int32 span = 10; int min = 3;
		span -= (.)min;
		Key((.)'A');
		String prev = scope .()..Append(StringView("xyz"));
		int r = data.Count + s.Length + ofs + im.mId + dict[7] + span + sGot + prev.Length;
		return (int32)r; // 3 + 4 + 5 + 1 + 5 + 7 + 100 + 3 = 128
	}
}

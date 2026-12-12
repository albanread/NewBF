// expect: 0
using System;
using System.Collections;
// extensions, partial types, nested types, protected among siblings, using static
namespace Shapes
{
	class Node
	{
		protected int mId; protected Node mNext; protected List<Node> mKids = new .() ~ DeleteContainerAndItems!(_);
		public this(int id) { mId = id; }
		protected virtual void OnAdd(Node kid) { }
		public T Add<T>(T kid) where T : Node { mKids.Add(kid); OnAdd(kid); return kid; }
		protected static int IdOf(Node n) => n.mId;
		protected struct Info { public int mA; }
		protected Info GetInfo() => .() { mA = mId };
	}
	class Group : Node
	{
		int mSum;
		public this() : base(100) { }
		protected override void OnAdd(Node kid) { base.OnAdd(kid); mSum += IdOf(kid); if (let g = kid as Group) { g.mSum++; g.mId++; } }
		public int Sum { get { int s = mSum; for (let k in mKids) if (k is Group) s += ((Group)k).Sum; return s; } }
		public int Deep() { Info i = base.GetInfo(); Node.Info j = this.GetInfo(); return i.mA + j.mA; }
		public class Iter { Group mG; int mI; public this(Group g) { mG = g; } public bool Next() => mI++ < mG.mKids.Count; public int Id => mG.mId; }
	}
	extension Node { public int mTag = 3; public int Tagged() => mTag + mId; }
	extension Group { public int Twice => Sum * 2; }
}
namespace System { extension String { public int Vowels() { int n = 0; for (let c in RawChars) if ("aeiou".Contains(c)) n++; return n; } } extension Int { public bool IsOdd => this % 2 != 0; } }
namespace System.Collections { extension List<T> where T : String { public int TotalLen() { int n = 0; for (let s in this) n += s.Length; return n; } } }
static class Help { public static int Cube(int n) => n * n * n; public const int cTen = 10; public static mixin Inc(var v) { v++; } }
namespace App
{
	using Shapes;
	using static Help;
	class Program
	{
		static int Main()
		{
			let g = scope Group(); g.Add(new Node(5)); let sub = g.Add(new Group()); sub.Add(new Node(2));
			if (g.Sum != 5 + 100 + 3) return 1;
			if (g.Twice != 216 || g.Tagged() != 103 || g.Deep() != 200) return 2;
			let it = scope Group.Iter(g); int n = 0; while (it.Next()) n++; if (n != 2 || it.Id != 100) return 3;
			if (scope String("aeroplane").Vowels() != 5 || !7.IsOdd || (4).IsOdd) return 4;
			let l = scope List<String>() { "ab", "cde" }; if (l.TotalLen() != 5) return 5;
			int k = 1; Inc!(k); if (Cube(k) != 8 || cTen != 10) return 6;
			return 0;
		}
	}
}

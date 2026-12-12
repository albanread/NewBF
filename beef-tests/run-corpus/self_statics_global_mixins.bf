// expect: 0
// N29: `Self.sX` names the current type's static (read, assigned, called
// on); a `static append` object is constructed; String.Set copies a view;
// corlib's global container mixins (ClearAndDeleteItems!,
// DeleteContainerAndItems!) expand in any file, their `for (var v in c)`
// variable bound; GC.Collect is accepted (nothing to collect).
using System;
using System.Collections;

class Program
{
	static class ClassG
	{
		public static append String sFirst;
		public static String sSecond = new .() ~ delete _;
		public static int sCount = 1;
		static public StringView sValue => Self.sFirst;
		static public void Set(StringView v)
		{
			Self.sFirst.Set(v);
			Self.sSecond.Set(v);
			Self.sCount += 2;
			ClassG.sSecond.Append('x');
		}
	}

	class Item
	{
		public static int sDel;
		public ~this() { sDel++; GC.Collect(false); }
	}

	class Owner
	{
		public List<Item> mItems = new .() ~ DeleteContainerAndItems!(_);
	}

	public static int32 Main()
	{
		int32 bad = 0;
		ClassG.Set("abc");
		if (ClassG.sValue != "abc") { bad |= 1; }
		if (ClassG.sSecond != "abcx") { bad |= 2; }
		if (ClassG.sCount != 3) { bad |= 4; }
		String s = scope .("hello");
		s.Set(StringView(s, 0, 2));
		if (s != "he") { bad |= 8; }

		List<Item> l = scope .();
		for (int i < 10)
			l.Add(new .());
		ClearAndDeleteItems!(l);
		if (Item.sDel != 10 || l.Count != 0) { bad |= 16; }
		{
			let owner = scope Owner();
			for (int i < 5)
				owner.mItems.Add(new .());
		}
		if (Item.sDel != 15) { bad |= 32; }
		return bad;
	}
}

// expect: 42
// N41: a text template with loops and conditions over a tree of values held as Objects and Variants.
using System;
using System.Collections;

class Values
{
	Dictionary<String, Object> mAll = new .() ~ { for (let kv in _) { delete kv.key; delete kv.value; } delete _; };
	Values mOuter;
	public this(Values outer = null) { mOuter = outer; }
	public Object this[StringView name]
	{
		get
		{
			if (mAll.TryGetAlt(name, ?, let v)) return v;
			return mOuter?[name];
		}
		set
		{
			if (mAll.TryAddAlt(name, let k, let v)) *k = new String(name);
			else delete *v;
			*v = value;
		}
	}
}

class Template
{
	StringView mText;
	public this(StringView text) { mText = text; }

	static bool Truth(Object o)
	{
		if (o == null) return false;
		switch (o.GetType())
		{
		case typeof(bool): return (bool)o;
		case typeof(int): return (int)o != 0;
		case typeof(String): return !((String)o).IsEmpty;
		default: return true;
		}
	}

	public bool Write(Values v, String o)
	{
		int at = 0;
		return Part(v, o, ref at, true) && at == mText.Length;
	}

	bool Part(Values v, String o, ref int at, bool live)
	{
		while (at < mText.Length)
		{
			int open = mText.IndexOf("{{", at);
			if (open < 0) open = mText.Length;
			if (live) o.Append(mText[at..<open]);
			at = open;
			if (open == mText.Length) return true;
			int close = mText.IndexOf("}}", open);
			if (close < 0) return false;
			StringView tag = mText[(open + 2)..<close];
			tag.Trim();
			if (tag == "end" || tag == "else") return true;
			at = close + 2;
			if (tag.StartsWith("if "))
			{
				bool yes = Truth(v[tag.Substring(3)]);
				if (!Part(v, o, ref at, live && yes)) return false;
				if (Tag(at) == "else")
				{
					Skip(ref at);
					if (!Part(v, o, ref at, live && !yes)) return false;
				}
				if (!Skip(ref at)) return false;
			}
			else if (tag.StartsWith("each "))
			{
				let list = v[tag.Substring(5)] as List<Values>;
				int body = at;
				if (list == null || list.IsEmpty || !live)
				{
					if (!Part(v, o, ref at, false)) return false;
				}
				else
				{
					for (let item in list)
					{
						at = body;
						if (!Part(item, o, ref at, true)) return false;
					}
				}
				if (!Skip(ref at)) return false;
			}
			else if (live)
			{
				let x = v[tag];
				if (x == null) o.AppendF("?{}?", tag); else x.ToString(o);
			}
		}
		return true;
	}

	StringView Tag(int at)
	{
		int close = at < mText.Length ? mText.IndexOf("}}", at) : -1;
		if (close < 0) return "";
		return mText[(at + 2)..<close]..ToString(scope String()) == "" ? "" : Trimmed(mText[(at + 2)..<close]);
	}
	static StringView Trimmed(StringView s) { var s; s.Trim(); return s; }
	bool Skip(ref int at)
	{
		int close = at < mText.Length ? mText.IndexOf("}}", at) : -1;
		if (close < 0) return false;
		at = close + 2;
		return true;
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Values v = scope .();
		v["who"] = new String("Ann");
		v["count"] = new box 2;
		v["count"] = new box 3;
		v["none"] = new box 0;
		v["late"] = new box true;
		List<Values> items = new .();
		defer { for (let i in items) delete i; }
		for (let s in String[?]("pen", "ink"))
		{
			Values i = new .(v);
			i["name"] = new String(s);
			if (s == "ink") i["last"] = new box true;
			items.Add(i);
		}
		v["items"] = items;
		void Check(StringView text, StringView want)
		{
			String o = scope .();
			if (!scope Template(text).Write(v, o)) o.Append("<bad>");
			if (o != want) { Console.WriteLine(o); bad++; }
		}
		Check("Dear {{who}}, {{ count }} {{x}}", "Dear Ann, 3 ?x?");
		Check("{{each items}}{{name}} of {{who}}{{if last}}.{{else}}, {{end}}{{end}}", "pen of Ann, ink of Ann.");
		Check("{{if none}}a{{if late}}b{{end}}{{else}}c{{if late}}d{{end}}{{end}}e", "cde");
		Check("{{each who}}x{{end}}y", "y");
		Check("{{if late}}a", "a<bad>");
		return bad == 0 ? 42 : (.)bad;
	}
}

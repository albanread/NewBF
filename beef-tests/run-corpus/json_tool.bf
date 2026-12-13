// expect: 42
// N41: a JSON parser, printer and path reader on an enum with payloads.
using System;
using System.Collections;

enum Json
{
	case Null;
	case Bool(bool b);
	case Number(double n);
	case Text(String s);
	case Array(List<Json> items);
	case Object(List<(String key, Json value)> fields);

	public void Release()
	{
		switch (this)
		{
		case .Text(let s): delete s;
		case .Array(let items):
			for (let i in items) i.Release();
			delete items;
		case .Object(let fields):
			for (let f in fields)
			{
				delete f.key;
				f.value.Release();
			}
			delete fields;
		default:
		}
	}

	public void Print(String o)
	{
		switch (this)
		{
		case .Null: o.Append("null");
		case .Bool(let b): o.Append(b ? "true" : "false");
		case .Number(let n): o.AppendF("{}", n);
		case .Text(let s): o.AppendF("\"{}\"", s);
		case .Array(let items):
			o.Append('[');
			for (let i in items)
			{
				if (@i.Index > 0) o.Append(',');
				i.Print(o);
			}
			o.Append(']');
		case .Object(let fields):
			o.Append('{');
			for (let (key, value) in fields)
			{
				if (@key.Index > 0) o.Append(',');
				o.AppendF("\"{}\":", key);
				value.Print(o);
			}
			o.Append('}');
		}
	}

	public Json this[StringView key]
	{
		get
		{
			if (this case .Object(let fields))
				for (let f in fields)
					if (f.key == key) return f.value;
			return .Null;
		}
	}
}

class Parser
{
	public enum Error { case End; case Unexpected(char8 c, int at); case BadNumber; }
	StringView mText;
	int mAt;

	public this(StringView text) { mText = text; }

	void Skip() { while (mAt < mText.Length && mText[mAt].IsWhiteSpace) mAt++; }

	Result<char8, Error> Peek()
	{
		Skip();
		if (mAt >= mText.Length) return .Err(.End);
		return mText[mAt];
	}

	Result<void, Error> Expect(char8 c)
	{
		let got = Try!(Peek());
		if (got != c) return .Err(.Unexpected(got, mAt));
		mAt++;
		return .Ok;
	}

	public Result<Json, Error> Parse()
	{
		let c = Try!(Peek());
		switch (c)
		{
		case '{':
			mAt++;
			let fields = new List<(String key, Json value)>();
			Json made = .Object(fields);
			bool ok = false;
			defer { if (!ok) made.Release(); }
			while (Try!(Peek()) != '}')
			{
				if (fields.Count > 0) Try!(Expect(','));
				String key = Try!(ReadText());
				fields.Add((key, .Null));
				Try!(Expect(':'));
				fields[fields.Count - 1].value = Try!(Parse());
			}
			mAt++;
			ok = true;
			return made;
		case '[':
			mAt++;
			let items = new List<Json>();
			bool ok2 = false;
			defer { if (!ok2) Json.Array(items).Release(); }
			while (Try!(Peek()) != ']')
			{
				if (items.Count > 0) Try!(Expect(','));
				items.Add(Try!(Parse()));
			}
			mAt++;
			ok2 = true;
			return Json.Array(items);
		case '"': return Json.Text(Try!(ReadText()));
		case 't', 'f', 'n':
			for (let (word, value) in scope (StringView, Json)[](("true", .Bool(true)), ("false", .Bool(false)), ("null", .Null)))
				if (mText.Substring(mAt).StartsWith(word))
				{
					mAt += word.Length;
					return value;
				}
			return .Err(.Unexpected(c, mAt));
		default:
			int from = mAt;
			while (mAt < mText.Length && (mText[mAt].IsDigit || "+-.eE".Contains(mText[mAt]))) mAt++;
			if (from == mAt) return .Err(.Unexpected(c, mAt));
			if (double.Parse(mText.Substring(from, mAt - from)) case .Ok(let d)) return Json.Number(d);
			return .Err(.BadNumber);
		}
	}

	Result<String, Error> ReadText()
	{
		Try!(Expect('"'));
		String s = new .();
		while (mAt < mText.Length)
		{
			char8 c = mText[mAt++];
			if (c == '"') return s;
			if (c == '\\' && mAt < mText.Length) c = mText[mAt++];
			s.Append(c);
		}
		delete s;
		return .Err(.End);
	}
}

class Program
{
	static void Check(StringView text, StringView want, ref int bad)
	{
		String o = scope .();
		switch (scope Parser(text).Parse())
		{
		case .Ok(var j):
			j.Print(o);
			j.Release();
		case .Err(.Unexpected(let c, let at)): o.AppendF("? {} {}", c, at);
		case .Err(let e): e.ToString(o);
		}
		if (o != want)
		{
			Console.WriteLine("{} gave {}", text, o);
			bad++;
		}
	}

	public static int32 Main()
	{
		int bad = 0;
		Check("[1, 2.5, -3, true, null]", "[1,2.5,-3,true,null]", ref bad);
		Check("{\"a\": {\"b\": [\"x\", {}]}, \"c\": false}", "{\"a\":{\"b\":[\"x\",{}]},\"c\":false}", ref bad);
		Check("[1, ]", "? ] 4", ref bad);
		Check("{\"a\": [1, 2}", "? } 11", ref bad);
		Check("[\"abc", "End", ref bad);
		Check("[1.2.3]", "BadNumber", ref bad);
		Json j = scope Parser("{\"who\": {\"name\": \"Ada\", \"born\": 1815}}").Parse().Value;
		if (!(j["who"]["name"] case .Text("Ada")) || !(j["who"]["none"] case .Null)) bad++;
		if (j["who"]["born"] case .Number(let n)) { if (n != 1815) bad++; } else bad++;
		j.Release();
		return bad == 0 ? 42 : (.)bad;
	}
}

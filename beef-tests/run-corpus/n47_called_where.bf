// expect: 42
// N47: what upstream's bindings of C libraries and its SDL2 use: a field of a
// function type called through a pointer in a struct, the static of the type
// around the one that is wanted, and local functions of one name.
using System;

static
{
	public function Outcome GetData(ref State state, out int userdata);
	public function int Twice(int n);
}

enum Outcome { Ok, Bad }

[CRepr]
struct Calls
{
	public GetData mGetData;
	public Twice mTwice;
}

[CRepr]
struct State
{
	public int mInstance;
	public int mData;
	public Calls* mCalls;
}

class Api
{
	public struct Options { public int mVersion; public int mLimit; }
	public struct Push { public Options mOptions; public int mJobs; }

	public static Options cOptionsInit = .() { mVersion = 3 };
	public static Push cPushInit = .() { mJobs = 1, mOptions = .cOptionsInit };
}

class Program
{
	static Outcome Data(ref State s, out int data)
	{
		data = s.mInstance + 5;
		return .Ok;
	}

	static int Doubled(int n) => n * 2;

	static Outcome Create(ref State s) => s.mCalls.mGetData(ref s, out s.mData);
	static int Through(State* s) => s.mCalls.mTwice(s.mInstance);

	static int Keys(StringView text)
	{
		bool Check(StringView text, StringView key, ref int32 val)
		{
			if (!text.StartsWith(key) || text[key.Length] != '=')
				return false;
			val = int32.Parse(text.Substring(key.Length + 1));
			return true;
		}

		bool Check(StringView text, String key, String val)
		{
			if (!text.StartsWith(key) || text[key.Length] != '=')
				return false;
			val.Append(text.Substring(key.Length + 1));
			return true;
		}

		int32 x = 0;
		int32 y = 0;
		let name = scope String();
		int found = 0;
		for (let part in text.Split(' ', .RemoveEmptyEntries))
		{
			if (Check(part, "x", ref x))
				found++;
			if (Check(part, "y", ref y))
				found++;
			if (Check(part, "file", name))
				found++;
		}
		return found * 100 + x + y + name.Length;
	}

	static int32 Main()
	{
		int32 wrong = 0;
		Calls calls = .() { mGetData = => Data, mTwice = => Doubled };
		State s = .() { mInstance = 8, mCalls = &calls };
		if (Create(ref s) != .Ok || s.mData != 13)
			wrong += 1;
		if (Through(&s) != 16)
			wrong += 2;
		if (Api.cPushInit.mOptions.mVersion != 3 || Api.cPushInit.mJobs != 1)
			wrong += 4;
		Api.Options o = .cOptionsInit;
		o.mLimit = 9;
		if (o.mVersion != 3 || Api.cOptionsInit.mLimit != 0)
			wrong += 8;
		if (Keys("x=7 file=ab.png y=5") != 318)
			wrong += 16;
		return 42 + wrong;
	}
}

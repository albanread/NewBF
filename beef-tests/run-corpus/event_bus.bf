// expect: 42
// N41: messages by type, with subscriptions that end themselves, filters, and an ordered log.
using System;
using System.Collections;

interface IMessage { int Weight { get; } }

struct Moved : IMessage { public int mX, mY; public this(int x, int y) { mX = x; mY = y; } public int Weight => 1; }
struct Said : IMessage { public String mText; public this(String t) { mText = t; } public int Weight => mText.Length; }

interface IChannel { void Clear(); int Count { get; } }

class Channel<T> : IChannel where T : struct, IMessage
{
	public delegate bool Handler(ref T m);
	class Sub
	{
		public Handler mHandler ~ delete _;
		public int mOrder;
		public int mLeft = -1;
	}
	List<Sub> mSubs = new .() ~ DeleteContainerAndItems!(_);

	public int Count => mSubs.Count;
	public void Clear() { ClearAndDeleteItems!(mSubs); }

	public void Add(Handler h, int order = 0, int times = -1)
	{
		Sub s = new .() { mHandler = h, mOrder = order, mLeft = times };
		int at = mSubs.FindIndex(scope [&](o) => o.mOrder > order);
		mSubs.Insert(at < 0 ? mSubs.Count : at, s);
	}

	public int Send(T message)
	{
		var message;
		int seen = 0;
		for (var s in mSubs)
		{
			seen++;
			bool more = s.mHandler(ref message);
			if (s.mLeft > 0 && --s.mLeft == 0)
			{
				@s.Remove();
				delete s;
			}
			if (!more) break;
		}
		return seen * message.Weight;
	}
}

class Bus
{
	Dictionary<Type, IChannel> mChannels = new .() ~ { for (let v in _.Values) delete (Object)v; delete _; };
	public Channel<T> Of<T>() where T : struct, IMessage
	{
		if (mChannels.TryAdd(typeof(T), let k, let v))
			*v = new Channel<T>();
		return (Channel<T>)*v;
	}
	public int Total { get { int n = 0; for (let c in mChannels.Values) n += c.Count; return n; } }
}

class Program
{
	int mSeen;
	String mLog = new .() ~ delete _;
	bool OnMoved(ref Moved m) { mSeen += m.mX * 10 + m.mY; return true; }

	public static int32 Main()
	{
		int bad = 0;
		Bus bus = scope .();
		Program p = scope .();
		bus.Of<Moved>().Add(new => p.OnMoved, 5);
		bus.Of<Moved>().Add(new (m) => { m.mX++; return m.mY >= 0; });
		if (bus.Of<Moved>().Send(.(1, 2)) != 2 || p.mSeen != 22) bad++;
		if (bus.Of<Moved>().Send(.(1, -2)) != 1 || p.mSeen != 22) bad++;
		int loud = 0;
		bus.Of<Said>().Add(new [=p, &loud](m) =>
			{
				p.mLog.Append(m.mText);
				for (let c in m.mText.RawChars) if (c == '!') loud++;
				return true;
			}, 0, 2);
		for (let t in String[?]("hey!", "you!!", "lost!")) bus.Of<Said>().Send(.(t));
		if (p.mLog != "hey!you!!" || loud != 3) { Console.WriteLine("{} {}", p.mLog, loud); bad++; }
		if (bus.Total != 2) bad++;
		bus.Of<Moved>().Clear();
		if (bus.Total != 0) bad++;
		return bad == 0 ? 42 : (.)bad;
	}
}

// expect: 42
// N41: a lift as a state machine with entry and exit actions, driven by a script.
using System;
using System.Collections;

class Lift
{
	public enum State { case Idle; case Moving(int to, int dir); case Open(int left); case Broken(String why); }
	public enum Input { case Call(int floor); case Tick; case Fault(String why); case Reset; }
	State mState = .Idle;
	int mFloor;
	Queue<int> mCalls = new .() ~ delete _;
	public String mLog = new .() ~ delete _;

	void Go(State next)
	{
		switch (mState)
		{
		case .Open: mLog.Append(")");
		case .Moving(let to, ?): if (next case .Broken) mLog.AppendF("!{}", to);
		default:
		}
		mState = next;
		switch (next)
		{
		case .Open(let left): mLog.AppendF("{}({}", mFloor, left);
		case .Broken(let why): mLog.AppendF("<{}>", why);
		default:
		}
	}

	void Next()
	{
		if (mCalls.Count == 0) { Go(.Idle); return; }
		int to = mCalls.PopFront();
		if (to == mFloor) Go(.Open(2));
		else Go(.Moving(to, to <=> mFloor));
	}

	public void Feed(Input input)
	{
		switch ((mState, input))
		{
		case (.Broken, .Reset):
			mCalls.Clear();
			Go(.Idle);
		case (.Broken, ?):
		case (?, .Fault(let why)): Go(.Broken(why));
		case (?, .Call(let floor)):
			if (!mCalls.Contains(floor)) mCalls.Add(floor);
			if (mState case .Idle) Next();
		case (.Moving(let to, let dir), .Tick):
			mFloor += dir;
			mLog.Append(dir > 0 ? '^' : 'v');
			if (mFloor == to) Go(.Open(2));
		case (.Open(let left), .Tick):
			if (left > 1) mState = .Open(left - 1); else Next();
		default:
		}
	}
}

class Program
{
	public static int32 Main()
	{
		int bad = 0;
		Lift l = scope .();
		l.Feed(.Call(2));
		l.Feed(.Call(1));
		l.Feed(.Call(1));
		for (int i < 8) l.Feed(.Tick);
		if (l.mLog != "^^2(2)v1(2)") { Console.WriteLine(l.mLog); bad++; }
		l.mLog.Clear();
		l.Feed(.Call(5));
		l.Feed(.Tick);
		l.Feed(.Fault("rope"));
		l.Feed(.Tick);
		l.Feed(.Call(3));
		l.Feed(.Reset);
		l.Feed(.Call(2));
		l.Feed(.Tick);
		if (l.mLog != "^!5<rope>2(2") { Console.WriteLine(l.mLog); bad++; }
		return bad == 0 ? 42 : (.)bad;
	}
}

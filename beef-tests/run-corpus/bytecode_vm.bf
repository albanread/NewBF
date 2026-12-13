// expect: 42
// N41: an assembler and a stack machine: labels, calls, a table of function pointers made by reflection-free registration, traps.
using System;
using System.Collections;

enum Code : uint8
{
	Push, Add, Sub, Mul, Less, Jump, JumpIf, Load, Store, Call, Return, Print, Halt, Dup, Max = 32
}

enum Trap
{
	case None;
	case Empty(int pc);
	case BadCode(uint8 code, int pc);
	case Steps;
}

class Assembler
{
	public List<uint8> mBytes = new .() ~ delete _;
	Dictionary<String, int32> mLabels = new .() ~ DeleteDictionaryAndKeys!(_);
	List<(String name, int32 at, int line)> mFix = new .() ~ { for (var f in _) delete f.name; delete _; };

	void Emit32(int32 v)
	{
		for (int i < 4)
			mBytes.Add((uint8)(v >> (i * 8)));
	}

	public Result<int, String> Assemble(StringView text, String why)
	{
		int line = 0;
		for (var raw in text.Split('\n'))
		{
			line++;
			int cut = raw.IndexOf(';');
			StringView s = cut >= 0 ? raw[0..<cut] : raw;
			s.Trim();
			if (s.IsEmpty) continue;
			if (s.EndsWith(':'))
			{
				String name = new .(s[0...^2]);
				if (!mLabels.TryAdd(name, (.)mBytes.Count))
				{
					why.AppendF("line {}: {} again", line, name);
					delete name;
					return .Err(why);
				}
				continue;
			}
			var parts = s.Split(' ');
			StringView op = parts.GetNext().Value;
			Code code;
			switch (Enum.Parse<Code>(op, true))
			{
			case .Ok(let c): code = c;
			case .Err:
				why.AppendF("line {}: no code '{}'", line, op);
				return .Err(why);
			}
			mBytes.Add(code.Underlying);
			switch (code)
			{
			case .Push, .Load, .Store:
				Emit32((.)int32.Parse(parts.GetNext().Value).GetValueOrDefault());
			case .Jump, .JumpIf, .Call:
				mFix.Add((new String(parts.GetNext().Value), (int32)mBytes.Count, line));
				Emit32(0);
			default:
			}
		}
		for (let f in mFix)
		{
			if (!mLabels.TryGetValue(f.name, let at))
			{
				why.AppendF("line {}: no label {}", f.line, f.name);
				return .Err(why);
			}
			*(int32*)&mBytes[f.at] = at;
		}
		return mBytes.Count;
	}
}

class Machine
{
	typealias Step = function Trap(Machine m);
	static Step[(int)Code.Max] sSteps;
	List<int32> mStack = new .() ~ delete _;
	List<int32> mCalls = new .() ~ delete _;
	int32[16] mVars;
	Span<uint8> mBytes;
	int mPc;
	bool mHalted;
	public String mOut = new .() ~ delete _;

	static this()
	{
		void Two(Code c, Step s) { sSteps[(int)c] = s; }
		Two(.Push, (m) => { m.mStack.Add(m.Arg()); return .None; });
		Two(.Add, (m) => m.Do((a, b) => a + b));
		Two(.Sub, (m) => m.Do((a, b) => a - b));
		Two(.Mul, (m) => m.Do((a, b) => a * b));
		Two(.Less, (m) => m.Do((a, b) => a < b ? 1 : 0));
		Two(.Jump, (m) => { m.mPc = m.Arg(); return .None; });
		Two(.JumpIf, => JumpIf);
		Two(.Load, (m) => { m.mStack.Add(m.mVars[m.Arg()]); return .None; });
		Two(.Store, (m) => { int32 at = m.Arg(); if (m.Pop() case .Ok(let v)) m.mVars[at] = v; else return .Empty(m.mPc); return .None; });
		Two(.Call, (m) => { int32 to = m.Arg(); m.mCalls.Add((.)m.mPc); m.mPc = to; return .None; });
		Two(.Return, (m) => { if (m.mCalls.IsEmpty) return .Empty(m.mPc); m.mPc = m.mCalls.PopBack(); return .None; });
		Two(.Print, (m) => { if (m.Pop() case .Ok(let v)) m.mOut.AppendF("{} ", v); else return .Empty(m.mPc); return .None; });
		Two(.Halt, (m) => { m.mHalted = true; return .None; });
		Two(.Dup, (m) => { if (m.mStack.IsEmpty) return .Empty(m.mPc); m.mStack.Add(m.mStack.Back); return .None; });
	}

	static Trap JumpIf(Machine m)
	{
		int32 to = m.Arg();
		switch (m.Pop())
		{
		case .Ok(0):
		case .Ok: m.mPc = to;
		case .Err: return .Empty(m.mPc);
		}
		return .None;
	}

	int32 Arg()
	{
		int32 v = *(int32*)&mBytes[mPc];
		mPc += 4;
		return v;
	}
	Result<int32> Pop() { if (mStack.IsEmpty) return .Err; return mStack.PopBack(); }
	Trap Do(function int32(int32 a, int32 b) f)
	{
		if (mStack.Count < 2) return .Empty(mPc);
		int32 b = mStack.PopBack();
		mStack.Back = f(mStack.Back, b);
		return .None;
	}

	public Trap Run(Span<uint8> bytes, int most = 10000)
	{
		mBytes = bytes;
		mPc = 0;
		mHalted = false;
		for (int i < most)
		{
			uint8 b = mBytes[mPc++];
			if (b >= (.)Code.Max || sSteps[b] == null) return .BadCode(b, mPc - 1);
			Trap t = sSteps[b](this);
			if (!(t case .None)) return t;
			if (mHalted) return .None;
		}
		return .Steps;
	}
}

class Program
{
	static void Run(StringView text, String o)
	{
		Assembler a = scope .();
		String why = scope .();
		if (a.Assemble(text, why) case .Err(let e)) { o.Append(e); return; }
		Machine m = scope .();
		Trap t = m.Run(a.mBytes);
		o.Append(m.mOut);
		if (!(t case .None)) o.AppendF("{}", t);
	}

	public static int32 Main()
	{
		int bad = 0;
		void Check(StringView text, StringView want)
		{
			String o = scope .();
			Run(text, o);
			if (o == want) return;
			Console.WriteLine("<{}> <{}>", o, want);
			bad++;
		}
		Check("""
			push 1
			store 0
			push 5        ; n
			store 1
			again:
			load 0
			load 1
			mul
			store 0
			load 1
			push 1
			sub
			dup
			store 1
			jumpif again
			load 0
			print
			push 7
			call square
			print
			halt
			square:
			store 2
			load 2
			load 2
			mul
			return
			""", "120 49 ");
		Check("push 1\nadd", "Empty(6)");
		Check("a:\njump a", "Steps");
		Check("jump b", "line 1: no label b");
		Check("halt\nfly 3", "line 2: no code 'fly'");
		Check("a:\na:", "line 2: a again");
		return bad == 0 ? 42 : (.)bad;
	}
}

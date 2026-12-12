// expect: 0
using System;
using System.Collections;
using System.Diagnostics;
// bank: protected through base and siblings, flags, Result errors, ToString
namespace Bank
{
	enum Rights { None = 0, Read = 1 << 0, Write = 1 << 1, Admin = .Read | .Write | 0x10 }
	enum TransferError { case NoFunds(int missing); case Denied; case Unknown(StringView name); }
	abstract class Account
	{
		static int sNext = 1;
		protected int mBalance;
		protected readonly int mId;
		protected Rights mRights = .Read;
		public String mName = new String() ~ delete _;
		public int Balance { get { return mBalance; } protected set { mBalance = value; } }
		public int Id => mId;
		public this(StringView name, int balance = 0) { mId = sNext++; mName.Set(name); mBalance = balance; }
		public abstract int Fee { get; }
		public virtual Result<void, TransferError> Send(Account to, int amount)
		{
			if (!mRights.HasFlag(.Write)) return .Err(.Denied);
			let need = amount + Fee;
			if (need > mBalance) return .Err(.NoFunds(need - mBalance));
			mBalance -= need;
			to.mBalance += amount;
			return .Ok;
		}
		public override void ToString(String outStr) { outStr.AppendF("#{} {}: {}", mId, mName, mBalance); }
	}
	class Basic : Account { public this(StringView n, int b) : base(n, b) { mRights |= .Write; } public override int Fee => 2; }
	class Gold : Basic { public this(StringView n, int b) : base(n, b) { } public override int Fee { get { return base.Fee / 2; } } public void Gift(Basic to) { to.[Friend]mBalance += 10; Balance = Balance - 10; } }
	class Locked : Account { public this() : base("locked") { } public override int Fee => 0; }
	class Program
	{
		static int Main()
		{
			let a = scope Basic("ann", 10); let b = scope Gold("bob", 100); let l = scope Locked();
			if (a.Send(b, 20) case .Err(let e)) { switch (e) { case .NoFunds(let m): if (m != 12) return 1; default: return 2; } } else return 3;
			if (l.Send(a, 1) case .Err(.Denied)) { } else return 4;
			if (b.Send(a, 50) case .Err) return 5;
			b.Gift(a);
			if (a.Balance != 70 || b.Balance != 39) return 6;
			let s = scope String(); for (Account x in scope Account[](a, b, l)) { x.ToString(s); s.Append(';'); }
			if (s != "#1 ann: 70;#2 bob: 39;#3 locked: 0;") { Console.WriteLine(s); return 7; }
			Rights r = .Admin; r &= ~.Read; if (r.HasFlag(.Read) || (int)r != 0x12) return 8;
			return 0;
		}
	}
}

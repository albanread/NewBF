// NewBF corlib — System.TimeSpan (N41), ported from upstream's TimeSpan.bf
// (Copyright (c) 2019 BeefyTech LLC, MIT): a length of time in ticks of a ten
// millionth of a second. As text it has the invariant form `[-][d.]hh:mm:ss[.fffffff]`;
// the forms of a culture and of one's own (`"hh':'mm"`) are not here.
struct TimeSpan : int64 {
	public const int64 TicksPerMillisecond = 10000;
	public const int64 TicksPerSecond = 10000000;
	public const int64 TicksPerMinute = 600000000;
	public const int64 TicksPerHour = 36000000000;
	public const int64 TicksPerDay = 864000000000;
	public static readonly TimeSpan Zero = TimeSpan(0);
	public static readonly TimeSpan MaxValue = TimeSpan(0x7FFFFFFFFFFFFFFF);
	public static readonly TimeSpan MinValue = TimeSpan(-0x7FFFFFFFFFFFFFFF - 1);

	public this(int64 ticks) { this = (TimeSpan)ticks; }
	// (Too long a time stops the program, as upstream.)
	public this(int hours, int minutes, int seconds) {
		int64 total = (int64)hours * 3600 + (int64)minutes * 60 + (int64)seconds;
		if (total > 922337203685 || total < -922337203685) { Runtime.FatalError("TimeSpan is too long"); }
		this = (TimeSpan)(total * 10000000);
	}
	public this(int32 days, int32 hours, int32 minutes, int32 seconds) {
		this = (TimeSpan)(((int64)days * 86400 + (int64)hours * 3600 + (int64)minutes * 60 + seconds) * 10000000);
	}
	public this(int32 days, int32 hours, int32 minutes, int32 seconds, int32 milliseconds) {
		int64 ms = ((int64)days * 86400 + (int64)hours * 3600 + (int64)minutes * 60 + seconds) * 1000 + milliseconds;
		this = (TimeSpan)(ms * 10000);
	}

	public int64 Ticks { get { return (int64)this; } }
	public int32 Days { get { return (int32)((int64)this / TicksPerDay); } }
	public int32 Hours { get { return (int32)((int64)this / TicksPerHour % 24); } }
	public int32 Minutes { get { return (int32)((int64)this / TicksPerMinute % 60); } }
	public int32 Seconds { get { return (int32)((int64)this / TicksPerSecond % 60); } }
	public int32 Milliseconds { get { return (int32)((int64)this / TicksPerMillisecond % 1000); } }
	public double TotalDays { get { return (double)(int64)this * (1.0 / 864000000000.0); } }
	public double TotalHours { get { return (double)(int64)this * (1.0 / 36000000000.0); } }
	public double TotalMinutes { get { return (double)(int64)this * (1.0 / 600000000.0); } }
	public double TotalSeconds { get { return (double)(int64)this * (1.0 / 10000000.0); } }
	public double TotalMilliseconds {
		get {
			double ms = (double)(int64)this * (1.0 / 10000.0);
			if (ms > 922337203685477.0) { return 922337203685477.0; }
			if (ms < -922337203685477.0) { return -922337203685477.0; }
			return ms;
		}
	}

	// To the nearest millisecond.
	static Result<TimeSpan> Interval(double value, double scale) {
		if (value != value) { return .Err; }
		double ms = value * scale + (value >= 0 ? 0.5 : -0.5);
		if (ms > 922337203685477.0 || ms < -922337203685477.0) { return .Err; }
		return .Ok(TimeSpan((int64)ms * 10000));
	}
	public static Result<TimeSpan> FromDays(double value) { return Interval(value, 86400000.0); }
	public static Result<TimeSpan> FromHours(double value) { return Interval(value, 3600000.0); }
	public static Result<TimeSpan> FromMinutes(double value) { return Interval(value, 60000.0); }
	public static Result<TimeSpan> FromSeconds(double value) { return Interval(value, 1000.0); }
	public static Result<TimeSpan> FromMilliseconds(double value) { return Interval(value, 1.0); }

	public Result<TimeSpan> Negate() {
		if ((int64)this == -0x7FFFFFFFFFFFFFFF - 1) { return .Err; }
		return .Ok(TimeSpan(-(int64)this));
	}
	// (The compiler writes `a - b` as this.)
	public static TimeSpan __nboperator_minus(TimeSpan lhs, TimeSpan rhs) { return TimeSpan((int64)lhs - (int64)rhs); }
	public static TimeSpan operator-(TimeSpan lhs, TimeSpan rhs) { return TimeSpan((int64)lhs - (int64)rhs); }

	static void Digits(String to, uint64 n, int count) {
		uint64 p = 1;
		for (int i = 1; i < count; i++) { p *= 10; }
		while (p > 0) {
			to.Append((char8)((uint8)'0' + (uint8)(n / p % 10)));
			p /= 10;
		}
	}
	public override void ToString(String outStr) {
		int64 t = (int64)this;
		uint64 n = (uint64)t;
		if (t < 0) {
			outStr.Append('-');
			n = (uint64)0 - n;
		}
		uint64 days = n / 864000000000;
		if (days != 0) {
			days.ToString(outStr);
			outStr.Append('.');
		}
		Digits(outStr, n / 36000000000 % 24, 2);
		outStr.Append(':');
		Digits(outStr, n / 600000000 % 60, 2);
		outStr.Append(':');
		Digits(outStr, n / 10000000 % 60, 2);
		uint64 part = n % 10000000;
		if (part != 0) {
			outStr.Append('.');
			Digits(outStr, part, 7);
		}
	}
}

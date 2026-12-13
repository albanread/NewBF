// NewBF corlib — System.DateTime (N42), ported from upstream's DateTime.bf
// (Copyright (c) 2019 BeefyTech LLC, MIT). Left out of a program that names
// none of it.
//
// As text it has the forms of upstream's one culture, English as in the United
// States (`M/d/yyyy h:mm:ss tt`); the standard letters and one's own patterns
// are upstream's, without eras, `zzz` and `K` of a time that is not UTC or
// local. The time of day is the machine's, the local zone the C library's.
enum DayOfWeek { Sunday, Monday, Tuesday, Wednesday, Thursday, Friday, Saturday }
enum DateTimeKind { Unspecified, Utc, Local }

struct DateTime : IFormattable {
	const int64 TicksPerDay = 864000000000;
	const int64 MaxTicks = 3155378975999999999;
	const int64 TicksMask = 0x3FFFFFFFFFFFFFFF;
	const int64 FileTimeOffset = 504911232000000000;

	[LinkName("newbf_clock_ticks")] static extern int64 ClockTicks();
	[LinkName("newbf_clock_offset")] static extern int32 ClockOffset(int64 ticks);

	public static readonly DateTime MinValue = DateTime(0);
	public static readonly DateTime MaxValue = DateTime(3155378975999999999);

	// Bits 0 to 61: the ticks (of a ten millionth of a second) since the first
	// day of the year 1; the two above: the kind.
	uint64 dateData;

	public this() { this.dateData = 0; }
	public this(int64 ticks) {
		if (ticks < 0 || ticks > MaxTicks) { Runtime.FatalError("DateTime: no such time"); }
		this.dateData = (uint64)ticks;
	}
	public this(int64 ticks, DateTimeKind kind) {
		if (ticks < 0 || ticks > MaxTicks) { Runtime.FatalError("DateTime: no such time"); }
		this.dateData = (uint64)ticks | ((uint64)kind << 62);
	}
	public this(int year, int month, int day) {
		this.dateData = (uint64)DateTime.Days(year, month, day) * (uint64)TicksPerDay;
	}
	public this(int year, int month, int day, int hour, int minute, int second) {
		this.dateData = (uint64)(DateTime.Days(year, month, day) * TicksPerDay + DateTime.TimeTicks(hour, minute, second));
	}
	public this(int year, int month, int day, int hour, int minute, int second, int millisecond) {
		if (millisecond < 0 || millisecond >= 1000) { Runtime.FatalError("DateTime: no such time"); }
		this.dateData = (uint64)(DateTime.Days(year, month, day) * TicksPerDay + DateTime.TimeTicks(hour, minute, second) + (int64)millisecond * 10000);
	}

	// The days of the year before this month (`month` 1 to 13).
	static int64 DaysBefore(int month, bool leap) {
		int64 d = 0;
		for (int m = 1; m < month; m++) {
			if (m == 2) { d += leap ? 29 : 28; }
			else if (m == 4 || m == 6 || m == 9 || m == 11) { d += 30; }
			else { d += 31; }
		}
		return d;
	}
	static bool Leap(int year) { return year % 4 == 0 && (year % 100 != 0 || year % 400 == 0); }
	static int64 Days(int year, int month, int day) {
		if (year < 1 || year > 9999 || month < 1 || month > 12 || day < 1) { Runtime.FatalError("DateTime: no such day"); }
		bool leap = DateTime.Leap(year);
		if (day > DaysBefore(month + 1, leap) - DaysBefore(month, leap)) { Runtime.FatalError("DateTime: no such day"); }
		int64 y = year - 1;
		return y * 365 + y / 4 - y / 100 + y / 400 + DaysBefore(month, leap) + day - 1;
	}
	static int64 TimeTicks(int hour, int minute, int second) {
		if (hour < 0 || hour >= 24 || minute < 0 || minute >= 60 || second < 0 || second >= 60) { Runtime.FatalError("DateTime: no such time"); }
		return ((int64)hour * 3600 + (int64)minute * 60 + (int64)second) * 10000000;
	}

	public static Result<int> DaysInMonth(int year, int month) {
		if (month < 1 || month > 12 || year < 1 || year > 9999) { return .Err; }
		bool leap = DateTime.Leap(year);
		return .Ok((int)(DaysBefore(month + 1, leap) - DaysBefore(month, leap)));
	}
	public static Result<bool> IsLeapYear(int year) {
		if (year < 1 || year > 9999) { return .Err; }
		return .Ok(DateTime.Leap(year));
	}

	// 0 the year, 1 the day of the year, 2 the month, 3 the day.
	int32 DatePart(int part) {
		int64 n = this.Ticks / TicksPerDay;
		int64 y400 = n / 146097;
		n -= y400 * 146097;
		int64 y100 = n / 36524;
		if (y100 == 4) { y100 = 3; }
		n -= y100 * 36524;
		int64 y4 = n / 1461;
		n -= y4 * 1461;
		int64 y1 = n / 365;
		if (y1 == 4) { y1 = 3; }
		if (part == 0) { return (int32)(y400 * 400 + y100 * 100 + y4 * 4 + y1 + 1); }
		n -= y1 * 365;
		if (part == 1) { return (int32)(n + 1); }
		bool leap = y1 == 3 && (y4 != 24 || y100 == 3);
		int m = 1;
		while (n >= DaysBefore(m + 1, leap)) { m++; }
		if (part == 2) { return (int32)m; }
		return (int32)(n - DaysBefore(m, leap) + 1);
	}

	public int64 Ticks { get { return (int64)this.dateData & TicksMask; } }
	uint64 KindBits { get { return this.dateData & 0xC000000000000000; } }
	public DateTimeKind Kind {
		get {
			uint64 k = this.dateData >> 62;
			if (k == 0) { return DateTimeKind.Unspecified; }
			if (k == 1) { return DateTimeKind.Utc; }
			return DateTimeKind.Local;
		}
	}
	static DateTime Raw(uint64 data) {
		DateTime d = DateTime();
		d.dateData = data;
		return d;
	}
	public DateTime Date {
		get {
			int64 ticks = this.Ticks;
			return DateTime.Raw((uint64)(ticks - ticks % TicksPerDay) | this.KindBits);
		}
	}
	public int32 Year { get { return this.DatePart(0); } }
	public int32 DayOfYear { get { return this.DatePart(1); } }
	public int32 Month { get { return this.DatePart(2); } }
	public int32 Day { get { return this.DatePart(3); } }
	public DayOfWeek DayOfWeek { get { return (DayOfWeek)((this.Ticks / TicksPerDay + 1) % 7); } }
	public int Hour { get { return (int)(this.Ticks / 36000000000 % 24); } }
	public int Minute { get { return (int)(this.Ticks / 600000000 % 60); } }
	public int Second { get { return (int)(this.Ticks / 10000000 % 60); } }
	public int Millisecond { get { return (int)(this.Ticks / 10000 % 1000); } }
	public TimeSpan TimeOfDay { get { return TimeSpan(this.Ticks % TicksPerDay); } }
	public int GetHashCode() { return (int)this.Ticks; }

	public static DateTime UtcNow { get { return DateTime(DateTime.ClockTicks(), DateTimeKind.Utc); } }
	public static DateTime Now { get { return DateTime.UtcNow.ToLocalTime(); } }
	public static DateTime Today { get { return DateTime.Now.Date; } }

	// `ticks`, or the nearest there is.
	static DateTime Near(int64 ticks, DateTimeKind kind) {
		if (ticks < 0) { return DateTime((int64)0, kind); }
		if (ticks > MaxTicks) { return DateTime(MaxTicks, kind); }
		return DateTime(ticks, kind);
	}
	public DateTime ToLocalTime() {
		if (this.Kind == DateTimeKind.Local) { return this; }
		int64 ticks = this.Ticks;
		return DateTime.Near(ticks + (int64)DateTime.ClockOffset(ticks) * 10000000, DateTimeKind.Local);
	}
	public DateTime ToUniversalTime() {
		if (this.Kind == DateTimeKind.Utc) { return this; }
		// (What is ahead of UTC then, seen from an hour that is near enough.)
		int64 ticks = this.Ticks;
		int64 near = ticks - (int64)DateTime.ClockOffset(ticks) * 10000000;
		return DateTime.Near(ticks - (int64)DateTime.ClockOffset(near) * 10000000, DateTimeKind.Utc);
	}
	public static DateTime SpecifyKind(DateTime value, DateTimeKind kind) { return DateTime(value.Ticks, kind); }

	// Windows' file times: ticks since the year 1601.
	public static DateTime FromFileTimeUtc(int64 fileTime) { return DateTime(fileTime + FileTimeOffset, DateTimeKind.Utc); }
	public static DateTime FromFileTime(int64 fileTime) { return DateTime.FromFileTimeUtc(fileTime).ToLocalTime(); }
	public Result<int64> ToFileTimeUtc() {
		int64 ticks = this.Ticks;
		if (this.Kind == DateTimeKind.Local) { ticks = this.ToUniversalTime().Ticks; }
		ticks -= FileTimeOffset;
		if (ticks < 0) { return .Err; }
		return .Ok(ticks);
	}
	public Result<int64> ToFileTime() { return this.ToUniversalTime().ToFileTimeUtc(); }
	public static Result<DateTime> FromBinaryRaw(int64 data) {
		if ((data & TicksMask) > MaxTicks) { return .Err; }
		return .Ok(DateTime.Raw((uint64)data));
	}
	public int64 ToBinaryRaw() { return (int64)this.dateData; }

	public Result<DateTime> AddTicks(int64 value) {
		int64 ticks = this.Ticks;
		if (value > MaxTicks - ticks || value < -ticks) { return .Err; }
		return .Ok(DateTime.Raw((uint64)(ticks + value) | this.KindBits));
	}
	// (As upstream: to the nearest millisecond, and what is too much stops the
	// program.)
	DateTime AddMillis(double value, double scale) {
		double ms = value * scale + (value >= 0 ? 0.5 : -0.5);
		if (!(ms > -315537897600000.0 && ms < 315537897600000.0)) { Runtime.FatalError("DateTime: no such time"); }
		int64 ticks = this.Ticks + (int64)ms * 10000;
		if (ticks < 0 || ticks > MaxTicks) { Runtime.FatalError("DateTime: no such time"); }
		return DateTime.Raw((uint64)ticks | this.KindBits);
	}
	public DateTime AddDays(double value) { return this.AddMillis(value, 86400000.0); }
	public DateTime AddHours(double value) { return this.AddMillis(value, 3600000.0); }
	public DateTime AddMinutes(double value) { return this.AddMillis(value, 60000.0); }
	public DateTime AddSeconds(double value) { return this.AddMillis(value, 1000.0); }
	public DateTime AddMilliseconds(double value) { return this.AddMillis(value, 1.0); }
	// To the same day of that month, or the last one it has.
	public Result<DateTime> AddMonths(int months) {
		if (months < -120000 || months > 120000) { return .Err; }
		int at = (int)this.Year * 12 + (int)this.Month - 1 + months;
		int y = at / 12;
		int m = at % 12 + 1;
		if (at < 12 || y > 9999) { return .Err; }
		bool leap = DateTime.Leap(y);
		int d = this.Day;
		int last = (int)(DaysBefore(m + 1, leap) - DaysBefore(m, leap));
		if (d > last) { d = last; }
		return .Ok(DateTime.Raw((uint64)(DateTime.Days(y, m, d) * TicksPerDay + this.Ticks % TicksPerDay) | this.KindBits));
	}
	public Result<DateTime> AddYears(int value) {
		if (value < -10000 || value > 10000) { return .Err; }
		return this.AddMonths(value * 12);
	}
	public TimeSpan Subtract(DateTime value) { return TimeSpan(this.Ticks - value.Ticks); }
	public Result<DateTime> Subtract(TimeSpan t) { return this.AddTicks(-t.Ticks); }

	public static int operator <=>(DateTime lhs, DateTime rhs) {
		int64 a = lhs.Ticks;
		int64 b = rhs.Ticks;
		if (a < b) { return -1; }
		return a > b ? 1 : 0;
	}
	public static Result<DateTime> operator +(DateTime d, TimeSpan t) { return d.AddTicks(t.Ticks); }
	public static DateTime operator -(DateTime d, TimeSpan t) {
		int64 ticks = d.Ticks - t.Ticks;
		if (ticks < 0 || ticks > MaxTicks) { Runtime.FatalError("DateTime: no such time"); }
		return DateTime.Raw((uint64)ticks | d.KindBits);
	}
	public static TimeSpan operator -(DateTime lhs, DateTime rhs) { return TimeSpan(lhs.Ticks - rhs.Ticks); }

	static StringView MonthName(int m) {
		switch (m) {
		case 1: return "January";
		case 2: return "February";
		case 3: return "March";
		case 4: return "April";
		case 5: return "May";
		case 6: return "June";
		case 7: return "July";
		case 8: return "August";
		case 9: return "September";
		case 10: return "October";
		case 11: return "November";
		default: return "December";
		}
	}
	static StringView DayName(int d) {
		switch (d) {
		case 0: return "Sunday";
		case 1: return "Monday";
		case 2: return "Tuesday";
		case 3: return "Wednesday";
		case 4: return "Thursday";
		case 5: return "Friday";
		default: return "Saturday";
		}
	}
	static void Digits(String to, int64 value, int count) {
		int64 scale = 1;
		for (int i = 1; i < count; i++) { scale *= 10; }
		while (value / scale >= 10) { scale *= 10; }
		while (scale > 0) {
			to.Append((char8)(48 + value / scale % 10));
			scale /= 10;
		}
	}

	public void ToString(String strBuffer) { this.ToString(strBuffer, StringView("G")); }
	public void ToString(String outString, IFormatProvider provider) { this.ToString(outString, StringView("G")); }
	public void ToString(String outString, String format, IFormatProvider provider) {
		if (format == null) { this.ToString(outString, StringView("G")); return; }
		this.ToString(outString, StringView(format));
	}
	public void ToLongDateString(String outString) { this.ToString(outString, StringView("D")); }
	public void ToLongTimeString(String outString) { this.ToString(outString, StringView("T")); }
	public void ToShortDateString(String outString) { this.ToString(outString, StringView("d")); }
	public void ToShortTimeString(String outString) { this.ToString(outString, StringView("t")); }
	public void ToString(String outString, StringView format) {
		if (format.Length != 1) {
			if (format.Length == 0) { this.ToString(outString, StringView("G")); return; }
			this.ByPattern(outString, format);
			return;
		}
		switch (format[0]) {
		case 'd': this.ByPattern(outString, "M/d/yyyy");
		case 'D': this.ByPattern(outString, "dddd, MMMM d, yyyy");
		case 'f': this.ByPattern(outString, "dddd, MMMM d, yyyy h:mm tt");
		case 'F': this.ByPattern(outString, "dddd, MMMM d, yyyy h:mm:ss tt");
		case 'g': this.ByPattern(outString, "M/d/yyyy h:mm tt");
		case 'G': this.ByPattern(outString, "M/d/yyyy h:mm:ss tt");
		case 'm', 'M': this.ByPattern(outString, "MMMM d");
		case 'o', 'O': this.ByPattern(outString, "yyyy'-'MM'-'dd'T'HH':'mm':'ss'.'fffffffK");
		case 'r', 'R': this.ByPattern(outString, "ddd, dd MMM yyyy HH':'mm':'ss 'GMT'");
		case 's': this.ByPattern(outString, "yyyy'-'MM'-'dd'T'HH':'mm':'ss");
		case 't': this.ByPattern(outString, "h:mm tt");
		case 'T': this.ByPattern(outString, "h:mm:ss tt");
		case 'u': this.ByPattern(outString, "yyyy'-'MM'-'dd HH':'mm':'ss'Z'");
		case 'U': this.ToUniversalTime().ByPattern(outString, "dddd, MMMM d, yyyy h:mm:ss tt");
		case 'y', 'Y': this.ByPattern(outString, "MMMM yyyy");
		default: Runtime.FatalError("DateTime: no such format");
		}
	}
	// Hours and minutes ahead of UTC, as `+01:00`.
	void Zone(String to, int count) {
		int64 s = 0;
		if (this.Kind != DateTimeKind.Utc) { s = DateTime.ClockOffset(this.ToUniversalTime().Ticks); }
		to.Append(s < 0 ? '-' : '+');
		if (s < 0) { s = -s; }
		DateTime.Digits(to, s / 3600, count == 1 ? 1 : 2);
		if (count > 2) {
			to.Append(':');
			DateTime.Digits(to, s / 60 % 60, 2);
		}
	}
	void ByPattern(String to, StringView f) {
		int i = 0;
		int n = f.Length;
		while (i < n) {
			char8 c = f[i];
			int count = 1;
			while (i + count < n && f[i + count] == c) { count++; }
			switch (c) {
			case 'h':
				int h = this.Hour % 12;
				DateTime.Digits(to, h == 0 ? 12 : h, count > 2 ? 2 : count);
			case 'H': DateTime.Digits(to, this.Hour, count > 2 ? 2 : count);
			case 'm': DateTime.Digits(to, this.Minute, count > 2 ? 2 : count);
			case 's': DateTime.Digits(to, this.Second, count > 2 ? 2 : count);
			case 'f', 'F':
				if (count > 7) { Runtime.FatalError("DateTime: no such format"); }
				int64 part = this.Ticks % 10000000;
				for (int k = count; k < 7; k++) { part /= 10; }
				int digits = count;
				if (c == 'F') {
					while (digits > 0 && part % 10 == 0) { part /= 10; digits--; }
					// (Nothing left of it, nor of the point before.)
					if (digits == 0 && to.EndsWith('.')) { to.Remove(to.Length - 1, 1); }
				}
				if (digits > 0) { DateTime.Digits(to, part, digits); }
			case 't':
				to.Append(this.Hour < 12 ? 'A' : 'P');
				if (count > 1) { to.Append('M'); }
			case 'd':
				if (count <= 2) { DateTime.Digits(to, this.Day, count); }
				else {
					StringView name = DateTime.DayName((int)((this.Ticks / TicksPerDay + 1) % 7));
					to.Append(count == 3 ? StringView(name.Ptr, 3) : name);
				}
			case 'M':
				if (count <= 2) { DateTime.Digits(to, this.Month, count); }
				else {
					StringView name = DateTime.MonthName(this.Month);
					to.Append(count == 3 ? StringView(name.Ptr, 3) : name);
				}
			case 'y':
				if (count <= 2) { DateTime.Digits(to, (int64)this.Year % 100, count); }
				else { DateTime.Digits(to, this.Year, count); }
			case 'z': this.Zone(to, count);
			case 'K':
				count = 1;
				if (this.Kind == DateTimeKind.Utc) { to.Append('Z'); }
				if (this.Kind == DateTimeKind.Local) { this.Zone(to, 3); }
			case '\'', '"':
				int k = i + 1;
				while (k < n && f[k] != c) {
					if (f[k] == '\\' && k + 1 < n) { k++; }
					to.Append(f[k]);
					k++;
				}
				if (k >= n) { Runtime.FatalError("DateTime: a quote without its end in the format"); }
				count = k + 1 - i;
			case '%': count = 1;
			case '\\':
				if (i + 1 >= n) { Runtime.FatalError("DateTime: no such format"); }
				to.Append(f[i + 1]);
				count = 2;
			default:
				to.Append(c);
				count = 1;
			}
			i += count;
		}
	}
}

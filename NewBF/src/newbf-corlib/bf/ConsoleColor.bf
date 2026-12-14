// NewBF corlib: the colours of the console (N43), by upstream Beef's names
// (BeefLibs, MIT, Copyright (c) 2019 BeefyTech LLC): the escapes that a
// terminal reads, written on every system.
enum ConsoleColor {
	case Black;
	case DarkBlue;
	case DarkGreen;
	case DarkCyan;
	case DarkRed;
	case DarkMagenta;
	case DarkYellow;
	case Gray;
	case DarkGray;
	case Blue;
	case Green;
	case Cyan;
	case Red;
	case Magenta;
	case Yellow;
	case White;

	public uint8 AnsiCode {
		get {
			switch (this) {
			case .Black: return 30;
			case .DarkRed: return 31;
			case .DarkGreen: return 32;
			case .DarkYellow: return 33;
			case .DarkBlue: return 34;
			case .DarkMagenta: return 35;
			case .DarkCyan: return 36;
			case .Gray: return 37;
			case .DarkGray: return 90;
			case .Red: return 91;
			case .Green: return 92;
			case .Yellow: return 93;
			case .Blue: return 94;
			case .Magenta: return 95;
			case .Cyan: return 96;
			case .White: return 97;
			}
		}
	}
}

extension Console {
	static ConsoleColor sForeground = .White;
	static ConsoleColor sBackground = .Black;
	public static ConsoleColor ForegroundColor {
		get { return sForeground; }
		set { sForeground = value; SetColors(); }
	}
	public static ConsoleColor BackgroundColor {
		get { return sBackground; }
		set { sBackground = value; SetColors(); }
	}
	public static void ResetColor() {
		sForeground = .White;
		sBackground = .Black;
		Console.Write("\x1B[0m");
	}
	static void SetColors() { Console.Write("\x1B[{};{}m", (int)sForeground.AnsiCode, (int)sBackground.AnsiCode + 10); }
	public static void Clear() { Console.Write("\x1B[2J\x1B[H"); }
}

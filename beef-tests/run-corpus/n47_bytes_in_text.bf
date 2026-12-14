// expect: 42
// N47: `\xAE` in a text is that byte, and no character.
using System;

class Program
{
	public static int32 Main()
	{
		int32 wrong = 0;
		char8* foot = (char8*)"\0\0\x49\x45\x4e\x44\xae\x42\x60\x82";
		uint8[10] want = .(0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82);
		for (int i < 10)
			if ((uint8)foot[i] != want[i])
				wrong |= 1;
		if (foot[10] != 0)
			wrong |= 2;
		String text = "a\xFF\xFEz";
		StringView view = "\x80\u{80}";
		if (text.Length != 4 || (uint8)text[1] != 0xFF || (uint8)text[2] != 0xFE || text[3] != 'z')
			wrong |= 4;
		if (view.Length != 3 || (uint8)view[0] != 0x80 || (uint8)view[1] != 0xC2)
			wrong |= 8;
		int n = 5;
		String made = scope $"\xC3\xA9={n}";
		if (made != "\u{E9}=5" || "a\xFF".Length != 2)
			wrong |= 16;
		return 42 + wrong;
	}
}

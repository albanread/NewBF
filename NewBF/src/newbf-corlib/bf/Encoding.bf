// NewBF corlib: System.Text.Encoding and UTF16 (N47), ported from upstream Beef
// (BeefLibs/corlib/src/Text/Encoding.bf and UTF16.bf, MIT, Copyright (c) 2019
// BeefyTech LLC), and the readers and writers that take one. Left out of a
// program that names none of it.
using System;
using System.IO;
using System.Text;
namespace System.Text
{
	abstract class Encoding : TextCoding
	{
		public enum DecodeError
		{
			case PartialDecode(int decodedBytes, int outChars);
			case FormatError;
		}

		public enum EncodeError
		{
			case PartialEncode(int inChars, int encodedBytes);
		}

		static ASCIIEncoding sASCII = new ASCIIEncoding() ~ delete _;
		static UTF8Encoding sUTF8 = new UTF8Encoding() ~ delete _;
		static UTF8EncodingWithBOM sUTF8WithBOM = new UTF8EncodingWithBOM() ~ delete _;
		static UTF16Encoding sUTF16 = new UTF16Encoding() ~ delete _;
		static UTF16EncodingWithBOM sUTF16WithBOM = new UTF16EncodingWithBOM() ~ delete _;

		public static ASCIIEncoding ASCII { get { return sASCII; } }
		public static UTF8Encoding UTF8 { get { return sUTF8; } }
		public static UTF8EncodingWithBOM UTF8WithBOM { get { return sUTF8WithBOM; } }
		public static UTF16Encoding UTF16 { get { return sUTF16; } }
		public static UTF16EncodingWithBOM UTF16WithBOM { get { return sUTF16WithBOM; } }

		// What a StreamWriter and a StreamReader ask (NewBF's own).
		public override Result<void> Put(StreamWriter to, StringView str)
		{
			int size = GetEncodedSize(str);
			uint8* buf = (uint8*)Internal.Malloc(size + 8);
			Result<void> res = .Err;
			if (Encode(str, Span<uint8>(buf, size)) case .Ok(let n))
				res = to.PutBytes(buf, n);
			Internal.Free(buf);
			return res;
		}

		public override int Get(Stream from, char8* buf)
		{
			uint8[1364] bytes = ?;
			int n = 0;
			// (A character that is cut off has its other bytes asked for.)
			while (true)
			{
				int more = 1360;
				if (n > 0)
				{
					if (GetCharUnitSize() == 1 || (n & 1) == 0 && (bytes[n - 1] & 0xFC) != 0xD8)
						break;
					more = (n & 1) != 0 ? 1 : 2;
				}
				int got = 0;
				if (n + more <= 1364 && from.TryRead(Span<uint8>(&bytes[n], more)) case .Ok(let read))
					got = read;
				if (got <= 0)
					break;
				n += got;
			}
			if (n == 0)
				return 0;
			if (DecodeToUTF8(Span<uint8>(&bytes[0], n), StringView(buf, 4096)) case .Ok(let chars))
				return chars;
			return 0;
		}

		public abstract int GetCharUnitSize();
		public abstract int GetEncodedLength(char32 c);
		public abstract int Encode(char32 c, Span<uint8> dest);
		public abstract int GetMaxCharCount(int size);

		public virtual int GetEncodedSize(StringView str)
		{
			int len = 0;
			for (char32 c in str.DecodedChars)
				len += GetEncodedLength(c);
			return len * GetCharUnitSize();
		}

		public virtual Result<int, EncodeError> Encode(StringView str, Span<uint8> dest) { return EncodeEach(str, dest); }

		protected Result<int, EncodeError> EncodeEach(StringView str, Span<uint8> dest)
		{
			uint8* destPtr = dest.Ptr;
			int sizeLeft = dest.Length;

			for (char32 c in str.DecodedChars)
			{
				int encSize = Encode(c, .(destPtr, sizeLeft));
				if (encSize > sizeLeft)
				{
					return .Err(.PartialEncode(@c.NextIndex, dest.Length - sizeLeft));
				}

				destPtr += encSize;
				sizeLeft -= encSize;
			}

			return dest.Length - sizeLeft;
		}

		/// Returns number of UTF8 characters required to hold the decoded result
		public abstract int GetDecodedUTF8Size(Span<uint8> bytes);

		/// Decodes from bytes to UTF8
		public abstract Result<int, DecodeError> DecodeToUTF8(Span<uint8> inBytes, StringView outChars);

		/// Decodes from bytes to UTF8
		public virtual Result<int, DecodeError> DecodeToUTF8(Span<uint8> inBytes, String outStr)
		{
			int utf8Len = GetDecodedUTF8Size(inBytes);

			int prevSize = outStr.Length;
			switch (DecodeToUTF8(inBytes, StringView(outStr.PrepareBuffer(utf8Len), utf8Len)))
			{
			case .Ok(let val):
				 return .Ok(val);
			case .Err(let err):
				switch (err)
				{
				case .PartialDecode(let decodedBytes, let outChars):
					outStr.[Friend]mLength = (.)(prevSize + outChars);
				case .FormatError:
				}
				return .Err(err);
			}
		}

		public static Encoding DetectEncoding(Span<uint8> data, out int bomSize)
		{
			bomSize = 0;
			if (data.Length < 2)
				return ASCII;

			if ((data[0] == 0xFE) && (data[1] == 0xFF))
			{
				// Big endian UTF16
				//bomSize = 2;
				return ASCII;
			}
			else if ((data[0] == 0xFF) && (data[1] == 0xFE))
			{
				// Little endian UTF16
				bomSize = 2;
				return UTF16WithBOM;
			}

			if (data.Length < 3)
				return ASCII;

			if ((data[0] == 0xEF) && (data[1] == 0xBB) && (data[2] == 0xBF))
			{
				// Big endian unicode
				bomSize = 3;
				return UTF8WithBOM;
			}

			return ASCII;
		}
	}

	class ASCIIEncoding : Encoding
	{
		public override int GetMaxCharCount(int size)
		{
			return size;
		}

		public override int GetCharUnitSize()
		{
			return 1;
		}

		public override int GetEncodedLength(char32 c)
		{
			return 1;
		}

		public override int Encode(char32 c, Span<uint8> dest)
		{
			dest[0] = (uint8)c;
			return 1;
		}

		public override Result<int, EncodeError> Encode(StringView str, Span<uint8> dest)
		{
			// Strings are by definition UTF8 so we can just memcpy
			//  Technically this gives us different results than individually encoding char32s
			//  but truncation will always be wrong for chars over 0x7F whereas UTF8 encoding will
			//  sometimes be right. We are really just opting for the fastest method at the time.

			if (dest.Length < str.Length)
			{
				Internal.MemCpy(dest.Ptr, str.Ptr, dest.Length);
				return .Err(.PartialEncode(dest.Length, dest.Length));
			}

			Internal.MemCpy(dest.Ptr, str.Ptr, str.Length);
			return str.Length;
		}

		public override int GetDecodedUTF8Size(Span<uint8> bytes)
		{
			return bytes.Length;
		}

		public override Result<int, DecodeError> DecodeToUTF8(Span<uint8> inBytes, StringView outChars)
		{
			if (outChars.Length < inBytes.Length)
			{
				Internal.MemCpy(outChars.Ptr, inBytes.Ptr, outChars.Length);
				return .Err(.PartialDecode(outChars.Length, outChars.Length));
			}
			Internal.MemCpy(outChars.Ptr, inBytes.Ptr, inBytes.Length);
			return .Ok(inBytes.Length);
		}
	}

	class UTF8Encoding : Encoding
	{
		public override int GetMaxCharCount(int size)
		{
			return size;
		}

		public override int GetCharUnitSize()
		{
			return 1;
		}

		public override int GetEncodedLength(char32 c)
		{
			return Text.UTF8.GetEncodedLength(c);
		}

		public override int Encode(char32 c, Span<uint8> dest)
		{
			return Text.UTF8.Encode(c, .((char8*)dest.Ptr, dest.Length));
		}

		public override Result<int, EncodeError> Encode(StringView str, Span<uint8> dest)
		{
			// Strings are by definition UTF8 so we can just memcpy.
			if (dest.Length < str.Length)
			{
				Internal.MemCpy(dest.Ptr, str.Ptr, dest.Length);
				return .Err(.PartialEncode(dest.Length, dest.Length));
			}

			Internal.MemCpy(dest.Ptr, str.Ptr, str.Length);
			return str.Length;
		}

		public override int GetDecodedUTF8Size(Span<uint8> bytes)
		{
			return bytes.Length;
		}

		public override Result<int, DecodeError> DecodeToUTF8(Span<uint8> inBytes, StringView outChars)
		{
			if (outChars.Length < inBytes.Length)
			{
				Internal.MemCpy(outChars.Ptr, inBytes.Ptr, outChars.Length);
				return .Err(.PartialDecode(outChars.Length, outChars.Length));
			}
			Internal.MemCpy(outChars.Ptr, inBytes.Ptr, inBytes.Length);
			return .Ok(inBytes.Length);
		}
	}

	class UTF8EncodingWithBOM : UTF8Encoding
	{
		public override int GetEncodedSize(StringView str)
		{
			return 3 + base.GetEncodedSize(str);
		}

		public override Result<int, EncodeError> Encode(StringView str, Span<uint8> dest)
		{
			uint8* destPtr = dest.Ptr;
			if (dest.Length < 3)
			{
				return .Err(.PartialEncode(0, 0));
			}

			if (dest.Length >= 3)
			{
				*(destPtr++) = 0xEF;
				*(destPtr++) = 0xBB;
				*(destPtr++) = 0xBF;
			}

			switch (base.Encode(str, .(destPtr, dest.Length - 3)))
			{
			case .Ok(let encSize):
				return .Ok(3 + encSize);
			case .Err(let err):
				switch (err)
				{
				case .PartialEncode(let inChars, let encodedBytes):
					return .Err(.PartialEncode(inChars, 3 + encodedBytes));
				}
			}
		}
	}

	class UTF16Encoding : Encoding
	{
		public override int GetMaxCharCount(int size)
		{
			return size / 2;
		}

		public override int GetCharUnitSize()
		{
			return 2;
		}

		public override int GetEncodedLength(char32 c)
		{
			return Text.UTF16.GetEncodedLength(c);
		}

		public override int Encode(char32 c, Span<uint8> dest)
		{
			return Text.UTF16.Encode(c, dest);
		}

		public override int GetDecodedUTF8Size(Span<uint8> bytes)
		{
			return Text.UTF16.GetLengthAsUTF8(Span<char16>((.)bytes.Ptr, bytes.Length / 2));
		}

		public override Result<int, DecodeError> DecodeToUTF8(Span<uint8> inBytes, StringView outChars)
		{
			char16* cPtr = (char16*)inBytes.Ptr;
			int bytesLeft = inBytes.Length;
			char8* outPtr = outChars.Ptr;
			int outLeft = outChars.Length;

			while (bytesLeft >= 2)
			{
				int charsLeft = bytesLeft / 2;
				let (c, len) = Text.UTF16.Decode(cPtr, charsLeft);
				if ((len == 2) && (charsLeft == 1))
				{
					// Failed to decode
					break;
				}
				cPtr += len;

				// Simple case
				if (c < '\x80')
				{
					*outPtr = (.)c;
					outPtr++;
					outLeft--;
					bytesLeft -= len * 2;
					continue;
				}

				int cOutLen = Text.UTF8.Encode(c, .(outPtr, outLeft));
				if (cOutLen > outLeft)
					break;

				outPtr += cOutLen;
				outLeft -= cOutLen;
				bytesLeft -= len * 2;
			}

			if (bytesLeft == 0)
				return .Ok(outChars.Length - outLeft);

			return .Err(.PartialDecode(inBytes.Length - bytesLeft, outChars.Length - outLeft));
		}
	}

	class UTF16EncodingWithBOM : UTF16Encoding
	{
		public override int GetEncodedSize(StringView str)
		{
			return 2 + base.GetEncodedSize(str);
		}

		public override Result<int, EncodeError> Encode(StringView str, Span<uint8> dest)
		{
			uint8* destPtr = dest.Ptr;
			if (dest.Length >= 2)
			{
				*(destPtr++) = 0xFF;
				*(destPtr++) = 0xFE;
			}

			Result<int, EncodeError> res = EncodeEach(str, Span<uint8>(destPtr, dest.Length - 2));
			switch (res)
			{
			case .Ok(let encSize):
				return .Ok(2 + encSize);
			case .Err(let err):
				switch (err)
				{
				case .PartialEncode(let inChars, let encodedBytes):
					return .Err(.PartialEncode(inChars, 2 + encodedBytes));
				}
			}
		}
	}

	class EncodedString
	{
		uint8* mData ~ delete _;
		int32 mSize;

		public uint8* Ptr
		{
			get
            {
                return mData;
			}
		}

		public int Size
		{
			get
			{
				return mSize;
			}
		}

		public this(StringView str, Encoding encoding)
		{
			mSize = (int32)encoding.GetEncodedSize(str);
			mData = new uint8[mSize]*;
			encoding.Encode(str, .(mData, mSize));
		}
	}

	public static class UTF16
	{
		public enum EncodeError
		{
			case Overflow(int len);
		}

		public static void Decode(char16* utf16Str, String outStr)
		{
			int utf8Len = GetLengthAsUTF8(utf16Str);
			outStr.Reserve(outStr.Length + utf8Len);

			char16* utf16Ptr = utf16Str;
			char16 utf16hi = 0;
			while (true)
			{
				char16 c = *(utf16Ptr++);
				char32 c32 = c;
				if (c32 == 0)
					break;
				if ((c >= '\u{D800}') && (c < '\u{DC00}'))
				{
					utf16hi = (char16)c;
					continue;
				}
				else if ((c >= '\u{DC00}') && (c < '\u{E000}'))
				{
					char16 utf16lo = c;
					c32 = (char32)(0x10000 | ((uint32)(utf16hi - 0xD800) << 10) | (uint32)(utf16lo - 0xDC00));
				}

				outStr.Append(c32);
			}
		}

		public static void Decode(Span<char16> utf16Str, String outStr)
		{
			int utf8Len = GetLengthAsUTF8(utf16Str);
			outStr.Reserve(outStr.Length + utf8Len);

			char16* utf16Ptr = utf16Str.Ptr;
			char16* utf16End = utf16Str.EndPtr;
			char16 utf16hi = 0;
			while (utf16Ptr < utf16End)
			{
				char16 c = *(utf16Ptr++);
				char32 c32 = c;
				if ((c >= '\u{D800}') && (c < '\u{DC00}'))
				{
					utf16hi = (char16)c;
					continue;
				}
				else if ((c >= '\u{DC00}') && (c < '\u{E000}'))
				{
					char16 utf16lo = c;
					c32 = (char32)(0x10000 | ((uint32)(utf16hi - 0xD800) << 10) | (uint32)(utf16lo - 0xDC00));
				}

				outStr.Append(c32);
			}
		}

		public static (char32 c, int8 cSize) Decode(char16* buf, int lenLeft = 0)
		{
			char16 c = buf[0];
			if ((c >='\u{D800}') && (c < '\u{DC00}'))
			{
				if (lenLeft == 1)
				{
					// This is considered a soft error
					return ((char32)c, 2);
				}

				char16 utf16lo = buf[1];
				if (utf16lo == 0)
				{
                    return ((char32)c, 1);
				}
				char32 c32 = (char32)(0x10000 | ((uint32)(c - 0xD800) << 10) | (uint32)(utf16lo - 0xDC00));
				return (c32, 2);
			}
			return (c, 1);
		}

		public static int GetLengthAsUTF8(char16* utf16Str)
		{
			int utf8len = 0;
			char16* c16Ptr = utf16Str;
			while (true)
			{
				let (c, encLen) = Decode(c16Ptr, 0);
				if (c == 0)
					return utf8len;
				c16Ptr += encLen;
				utf8len += UTF8.GetEncodedLength(c);
			}
		}

		public static int GetLengthAsUTF8(Span<char16> utf16Str)
		{
			int utf8len = 0;
			char16* c16Ptr = utf16Str.Ptr;
			int lenLeft = utf16Str.Length;
			while (lenLeft > 0)
			{
				let (c, encLen) = Decode(c16Ptr, lenLeft);
				c16Ptr += encLen;
				lenLeft -= encLen;
				utf8len += UTF8.GetEncodedLength(c);
			}
			return utf8len;
		}

		public static bool Equals(char16* utf16Str, String str)
		{
			int strIdx = 0;
			char16* c16Ptr = utf16Str;
			while (true)
			{
				let (cA, encLenA) = Decode(c16Ptr);
				if (strIdx == str.Length)
					return cA == 0;
				let (cB, encLenB) = str.GetChar32(strIdx);
				if (cA != cB)
					return false;
				c16Ptr += encLenA;
				strIdx += encLenB;
			}
		}

		public static int GetMaxEncodedLen(int utf8Len)
		{
			//  Consider all incoming chars are < \u80, each incoming char8 equals one outgoing char16 (utfLen * 1)
			//  For chars from \u80 to \u7FF, then two incoming char8 equals one outgoing char16 (utfLen * 0.5)
			//  For chars from \u800 to \u7FFF, then three incoming char8 equals one or two char16s (utfLen * 0.33) to (utfLen * 0.67)
			//  For chars from \u1000 to \u10FFFF, then four incoming char8 equals two outgoing char16s (utfLen * 0.5)
			return utf8Len;
		}

		public static int GetEncodedLength(char32 c)
		{
			if (c <= '\u{FFFF}')
				return 1;
			return 2;
		}

		public static int GetEncodedLen(StringView str)
		{
			int len = 0;
			for (var c in str.DecodedChars)
			{
				if (c <= '\u{FFFF}')
				{
					len++;
				}
				else
					len += 2;
			}
			return len;
		}

		public static int Encode(char32 c, Span<uint8> dest)
		{
			if (c <= '\u{FFFF}')
			{
				if (dest.Length >= 2)
					*((char16*)dest.Ptr) = (char16)c;
				return 2;
			}
			else
			{
				if (dest.Length >= 4)
				{
                    *((char16*)dest.Ptr) = (char16)((((int32)c - 0x10000) >> 10) + 0xD800);
					*((char16*)dest.Ptr + 1) = (char16)((((int32)c - 0x10000) & 0x3FF) + 0xDC00);
				}
				return 4;
			}
		}

		public static Result<int, EncodeError> Encode(StringView str, char16* outUTF16Buf, int bufLen)
		{
			char16* buf = outUTF16Buf;
			int bufLeft = bufLen;

			void EncodeChar(char16 c)
			{
				if (buf != null)
					*(buf++) = (char16)c;
				if (--bufLeft == 0)
					buf = null;
			}

			for (var c in str.DecodedChars)
			{
				if (c <= '\u{FFFF}')
				{
					EncodeChar((char16)c);
				}
				else
				{
					int32 valLeft = (int32)c - 0x10000;
					EncodeChar((char16)((valLeft >> 10) + 0xD800));
					EncodeChar((char16)((valLeft & 0x3FF) + 0xDC00));
				}
			}

			int encodedLen = bufLen - bufLeft;
			if (bufLeft < 0)
				return .Err(.Overflow(encodedLen));
			return .Ok(encodedLen);
		}

		public static int CStrLen(char16* str)
		{
			for (int i = 0; true; i++)
				if (str[i] == 0)
					return i;
		}
	}
}

namespace System.IO
{
	// (As those of a TextCoding, so that `.UTF8` is an Encoding there.)
	extension StreamReader
	{
		public this(Stream stream, Encoding encoding, bool detectEncodingFromByteOrderMarks, int32 bufferSize, bool ownsStream = false) : this()
		{
			this.mStream = stream;
			this.mOwnsStream = ownsStream;
			this.mCoding = encoding;
			this.mDetect = detectEncodingFromByteOrderMarks;
		}
	}

	extension StreamWriter
	{
		public this(Stream stream, Encoding encoding, int32 bufferSize, bool ownsStream = false)
		{
			this.mStream = stream;
			this.mOwnsStream = ownsStream;
			this.mCoding = encoding;
		}
	}

	extension File
	{
		public static Result<void> WriteAllText(StringView path, StringView text, Encoding encoding)
		{
			// (As upstream: a text that the encoding has not enough room for,
			// as ASCII for one of other characters, makes no file.)
			int size = encoding.GetEncodedSize(text);
			uint8* buf = (uint8*)Internal.Malloc(size + 8);
			bool done = encoding.Encode(text, Span<uint8>(buf, size)) case .Ok(size);
			if (done)
			{
				StreamWriter w = scope StreamWriter();
				done = w.Create(path) case .Ok;
				if (done)
					done = w.PutBytes(buf, size) case .Ok;
			}
			Internal.Free(buf);
			return done ? Result<void>.Ok : Result<void>.Err;
		}
	}
}

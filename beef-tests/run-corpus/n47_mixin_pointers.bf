// expect: 42
using System;
enum St { A, B }
class Program
{
	public struct Arr { public void* m_p; public int m_element_size; public int m_size; }
	public struct Dec { public uint32 m_state; public int b; }
	public struct Big { public Dec m_decomp; public Arr a; public Arr* pa; }
	static mixin init(var r)
	{
		r.m_state = 0;
	}
	static mixin SET(var array_ptr, var element_size)
	{
		array_ptr.m_element_size = element_size;
	}
	static mixin PTR<T>(var array_ptr, int index)
	{
		&((T*)(array_ptr.m_p))[index]
	}
	static mixin EL<T>(var array_ptr, int index)
	{
		((T*)(array_ptr.m_p))[index]
	}
	static mixin W(var p, var v) { wr((uint8*)(p), (uint16)(v)); }
	static void wr(uint8* p, uint16 v) { p[0] = (uint8)v; p[1] = (uint8)(v >> 8); }

	public static int32 Main()
	{
		Dec d; init!(&d);
		Big b = .();
		b.m_decomp.m_state = 5;
		Big* p = &b;
		init!(&p.m_decomp);
		SET!(&p.a, sizeof(uint32));
		uint32[4] buf = .(1, 2, 3, 4);
		p.a.m_p = &buf;
		*PTR!<uint32>(&p.a, 2) = (uint32)9;
		uint32* q = PTR!<uint32>(&p.a, 1);
		buf[0] = EL!<uint32>(&p.a, 2) - 2;
		W!(q, 0x1234);
		int r = 0;
		if (p.a.m_element_size == 4) r += 1;
		if (d.m_state == 0 && b.m_decomp.m_state == 0) r += 2;
		if (buf[2] == 9) r += 4;
		if (*q == 0x1234) r += 8;
		if (buf[0] == 7) r += 16;
		return (int32)r + 11;
	}
}

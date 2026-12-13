// expect: 131
// Pointer indexing over a char8* buffer (byte stride): write two bytes, read
// them back, sum. (malloc/free resolve via the CRT in the JIT.)
class Program {
	// N12: C symbols are declared; a bare unknown name is a diagnostic.
	[LinkName("malloc")] static extern void* malloc(int size);
	[LinkName("free")] static extern void free(void* p);
	public static int32 Main() {
		char8* buf = (char8*)malloc(4);
		buf[0] = (char8)65;
		buf[1] = (char8)66;
		int32 r = (int32)buf[0] + (int32)buf[1];
		free(buf);
		return r;
	}
}

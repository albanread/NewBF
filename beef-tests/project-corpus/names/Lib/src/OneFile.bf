#define ONE_FILE
#undef LIB_OWN
public class OneFile
{
	public static int32 Seen()
	{
#if ONE_FILE && !LIB_OWN
		return 1;
#else
		return 0;
#endif
	}
}

long map(long x, long a, long b, long c, long d) { return b == a ? c : (x - a) * (d - c) / (b - a) + c; }
float radians(float d) { return d * 0.017453292519943295; }
float degrees(float r) { return r * 57.29577951308232; }
unsigned char bitRead(unsigned long x, int n) { return (x >> n) & 1; }
#define bitSet(x, n) ((x) |= (1UL << (n)))
#define bitClear(x, n) ((x) &= ~(1UL << (n)))
#define bitToggle(x, n) ((x) ^= (1UL << (n)))
#define bitWrite(x, n, v) ((v) ? bitSet(x, n) : bitClear(x, n))
unsigned char lowByte(unsigned int x) { return x & 255; }
unsigned char highByte(unsigned int x) { return (x >> 8) & 255; }
void digitalToggle(int p) { digitalWrite(p, !digitalRead(p)); }
char *makeKeymap(char *k) { return k; }
void yield() { delayMicroseconds(1); }
long labs(long x) { return x < 0 ? -x : x; }
long lround(double x) { return round(x); }
double powf(double a, double b) { return pow(a, b); }
double sqrtf(double a) { return sqrt(a); }
double sinf(double a) { return sin(a); }
double cosf(double a) { return cos(a); }
double cbrt(double a) { return a < 0 ? -pow(-a, 1.0 / 3) : pow(a, 1.0 / 3); }
char *cs_tok = 0;
char *strtok(char *s, const char *d) { if (!s) s = cs_tok; if (!s) return 0; while (*s && strchr(d, *s)) s++; if (!*s) { cs_tok = 0; return 0; } char *r = s; while (*s && !strchr(d, *s)) s++; if (*s) { *s = 0; cs_tok = s + 1; } else cs_tok = 0; return r; }
char *strncat(char *d, const char *s, unsigned int n) { char *p = d; while (*p) p++; while (n-- && *s) *p++ = *s++; *p = 0; return d; }
char *strrchr(char *s, int c) { char *r = 0; do { if (*s == (char)c) r = s; } while (*s++); return r; }
char *strdup(const char *s) { char *p = (char *)malloc(strlen(s) + 1); return p ? strcpy(p, s) : 0; }
char *strlwr(char *s) { for (char *p = s; *p; p++) *p = tolower(*p); return s; }
char *strupr(char *s) { for (char *p = s; *p; p++) *p = toupper(*p); return s; }
int memcmp(const void *a, const void *b, unsigned int n) { const unsigned char *p = (const unsigned char *)a; const unsigned char *q = (const unsigned char *)b; while (n--) { if (*p != *q) return *p - *q; p++; q++; } return 0; }
int strcasecmp(const char *a, const char *b) { while (*a && tolower(*a) == tolower(*b)) { a++; b++; } return tolower(*a) - tolower(*b); }
int strncasecmp(const char *a, const char *b, unsigned int n) { while (n && *a && tolower(*a) == tolower(*b)) { a++; b++; n--; } return n ? tolower(*a) - tolower(*b) : 0; }
long strtol(const char *s, char **e, int b) { while (isspace(*s)) s++; bool m = *s == '-'; if (*s == '-' || *s == '+') s++; if ((b == 0 || b == 16) && s[0] == '0' && (s[1] == 'x' || s[1] == 'X')) { s += 2; b = 16; } if (b == 0) b = s[0] == '0' ? 8 : 10; long v = 0; while (*s) { int d = isdigit(*s) ? *s - '0' : isalpha(*s) ? toupper(*s) - 'A' + 10 : 99; if (d >= b) break; v = v * b + d; s++; } if (e) *e = (char *)s; return m ? -v : v; }
unsigned long strtoul(const char *s, char **e, int b) { return strtol(s, e, b); }
char *cs_base(unsigned long v, char *d, int b) { char t[34]; int i = 0; do { int k = v % b; t[i++] = k < 10 ? '0' + k : 'a' + k - 10; v /= b; } while (v); char *p = d; while (i) *p++ = t[--i]; *p = 0; return d; }
char *ltoa(long v, char *d, int b) { if (v < 0 && b == 10) { *d = '-'; cs_base(-v, d + 1, b); return d; } return cs_base(v, d, b); }
char *itoa(int v, char *d, int b) { if (v < 0 && b == 10) return ltoa(v, d, b); return cs_base((unsigned int)v, d, b); }
char *utoa(unsigned int v, char *d, int b) { return cs_base(v, d, b); }
char *ultoa(unsigned long v, char *d, int b) { return cs_base(v, d, b); }
void qsort(void *a, unsigned int n, unsigned int z, int (*f)(const void *, const void *)) { char *p = (char *)a; for (unsigned int i = 1; i < n; i++) for (unsigned int j = i; j > 0; j--) { char *q = p + j * z; char *r = q - z; if (f(r, q) <= 0) break; for (unsigned int k = 0; k < z; k++) { char t = q[k]; q[k] = r[k]; r[k] = t; } } }
#define strcpy_P strcpy
#define strcat_P strcat
#define strcmp_P strcmp
#define strlen_P strlen
#define sprintf_P sprintf
#define memcpy_P memcpy
#define pgm_read_ptr(p) (*(p))
#define pgm_read_byte_near pgm_read_byte
#define pgm_read_word_near pgm_read_word
#define isDigit isdigit
#define isAlpha isalpha
#define isAlphaNumeric isalnum
#define isSpace isspace
#define isWhitespace isspace
#define isUpperCase isupper
#define isLowerCase islower
bool ispunct(int c) { return c > 32 && c < 127 && !isalnum(c); }
bool isxdigit(int c) { return isdigit(c) || (toupper(c) >= 'A' && toupper(c) <= 'F'); }
#define isPunct ispunct
#define isHexadecimalDigit isxdigit

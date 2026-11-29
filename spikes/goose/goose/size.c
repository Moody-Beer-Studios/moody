// The size C gives the Goose struct, to check the one Goose states (and Rust allocates).
#include "saturator.h"
int64_t goose_sat_sizeof(void) { return (int64_t)sizeof(Sat_g); }

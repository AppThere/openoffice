#include "gtest/gtest.h"
#include <stdio.h>

TEST(SimpleGTest, Success) {
    printf("Inside test body!\n");
    SUCCEED();
}

int main(int argc, char **argv) {
    printf("Starting main of simple gtest...\n");
    ::testing::InitGoogleTest(&argc, argv);
    printf("InitGoogleTest complete, running tests...\n");
    int result = RUN_ALL_TESTS();
    printf("RUN_ALL_TESTS complete, returning %d...\n", result);
    return result;
}

#include <iostream>
#include <string>

// 用城市名称生成问候语
std::string greet(const std::string& city) {
    return "Hello, " + city + "!";
}

int main() {
    const auto message = greet("杭州");
    std::cout << message << std::endl;
    return 0;
}

#include <iostream>
#include <string>

#include <nlohmann/json.hpp>

using nlohmann::json;

static json act(const json &context, const json &legal) {
    // Use context for your own strategy. This example checks or calls.
    (void)context;
    return {{"kind", legal.at("can_check").get<bool>() ? "check" : "call"}};
}

int main() {
    std::string line;
    if (!std::getline(std::cin, line)) {
        return 0;
    }
    try {
        const auto hello = json::parse(line);
        if (hello.at("type") != "hello" || hello.at("protocol_version") != 1) {
            std::cerr << "Expected hello with protocol_version 1\n";
            return 1;
        }
        std::cout << json{{"type", "ready"}, {"protocol_version", 1}}.dump() << std::endl;
        while (std::getline(std::cin, line)) {
            const auto message = json::parse(line);
            const auto &type = message.at("type");
            if (type == "goodbye") {
                return 0;
            }
            if (type == "request_action") {
                const json reply = {
                    {"type", "action"},
                    {"request_id", message.at("request_id")},
                    {"action", act(message.at("context"), message.at("legal"))},
                };
                std::cout << reply.dump() << std::endl;
            }
        }
    } catch (const std::exception &error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}

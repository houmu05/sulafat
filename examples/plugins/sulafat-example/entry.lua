-- Sulafat 示例插件（仅用于验证原生版的 Lua 加载与插件清单展示）。
-- 它不申请网络/媒体权限，也不提供任何音源或在线内容。

local plugin = {}

function plugin.call(operation, args)
    if operation == "describe" then
        return {
            description = "Sulafat 示例插件：验证 Luau 运行时与插件列表（不提供音源）",
            providers = {
                { id = "example", name = "示例提供方" },
            },
        }
    end
    if operation == "search" then
        return { items = {} }
    end
    if operation == "resolve" then
        return {}
    end
    return {}
end

return plugin

" CharCoal syntax for Neovim and Vim
if exists("b:current_syntax")
  finish
endif

syntax keyword coalKeyword if elif else otherwise then repeat while loop for in
syntax keyword coalKeyword return ret break continue try catch throw raise match
syntax keyword coalKeyword use input async await test pass lambda
syntax keyword coalKeyword set let
syntax keyword coalNatural is greater more less than at least most equal equals
syntax keyword coalNatural each times time to from be
syntax keyword coalOperatorWord and or not
syntax keyword coalConstant true false null
syntax keyword coalVariable me
syntax keyword coalType func function method fn class property inherit

syntax match coalComment "#.*$"
syntax match coalString /"\([^"\\]\|\\.\)*"/
syntax match coalNumber /\<\d\+\%(\.\d\+\)\?\>/
syntax match coalFunction /\v<(func|function|method|fn)\s+\zs\w+/
syntax match coalClass /\v<class>\s+\zs\w+/
syntax match coalOperator /==\|!=\|<=\|>=\|&&\|||\|\/\/\|\*\*\|[+\-*/%<>=!]/
syntax match coalPunctuation /[.,:;]/
syntax match coalPunctuation /[{}\[\]()]/

highlight default link coalKeyword Keyword
highlight default link coalNatural Keyword
highlight default link coalOperatorWord Operator
highlight default link coalConstant Constant
highlight default link coalVariable Identifier
highlight default link coalType StorageType
highlight default link coalComment Comment
highlight default link coalString String
highlight default link coalNumber Number
highlight default link coalFunction Function
highlight default link coalClass Type
highlight default link coalOperator Operator
highlight default link coalPunctuation Delimiter

let b:current_syntax = "coal"
